//! Drive one worktree on its own loop. No transaction or shared dispatcher here.
mod complete;
mod config;
mod confirm;
mod drive;
mod executable;
mod groups;
mod host;
pub use host::ProcessProject;
use host::{Host, Spec};
mod learn;
mod logs;
mod plan;
mod quiet;
mod remote;
mod run;
pub use remote::heals;
mod scan;
mod status;
mod writer;
pub use run::PendingRun;
pub use status::{Control, FileDetailView, FileStatus, FileView, Status, StatusView};

use crate::{
    keying::{GlobListings, Index, Keying, Observation},
    listing::{Listing, Pass},
    outcomes::{Known, Outcome, Outcomes, ResultBatch},
    paths::PathId,
    revision::{Ledger, Record, Staged},
};
use config::Config;
use plan::Inventory;
use run::Flight;
use scan::Scan;
use squeal_json::{Value, object};
use squeal_keys::volatile::TempRoots;
use squeal_scheduler::{FileId, Phase, Placement, Scheduler};
use squeal_store::repos::TestFileRef;
use squeal_watch::Watch;
use squeal_wire::runner::{InvalidatedPath, Session};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    time::Duration,
};
use writer::PendingPass;

fn text(path: &Path) -> io::Result<&str> {
    path.to_str()
        .ok_or_else(|| io::Error::other("non-UTF8 host path"))
}
fn slot(n: usize) -> io::Result<u32> {
    n.try_into().map_err(io::Error::other)
}

pub struct Registration {
    pub env: WorktreeEnv,
    pub cli: PathBuf,
    /// Explicit, trusted commands only. `requires.commands` is not execution permission.
    pub processes: Vec<ProcessProject>,
    /// Unique per registration, including after a restart. Prefix for durable run ids.
    pub incarnation: String,
    pub git_timeout: Duration,
    pub call_timeout: Duration,
    pub close_timeout: Duration,
    pub coverage_provider: Option<PathBuf>,
    pub background: Placement,
    pub promoted: Placement,
}
impl Registration {
    pub fn new(env: WorktreeEnv, cli: PathBuf, incarnation: String) -> Self {
        Self {
            env,
            cli,
            processes: vec![],
            incarnation,
            git_timeout: Duration::from_secs(5),
            call_timeout: Duration::from_secs(30),
            close_timeout: Duration::from_secs(2),
            coverage_provider: None,
            background: Placement::Local,
            promoted: Placement::Local,
        }
    }
}

/// Exact file membership from a complete inventory, not inferred from keys.
/// The writer must also prove this is the inventory matching `Seed::rows`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExactInputs {
    pub worktree: String,
    pub revision: i64,
    pub names: Vec<Vec<u8>>,
}

/// One trusted snapshot. Observations are merged `observed`/`environmentObserved`.
#[derive(Clone, Default)]
pub struct Seed {
    pub revision: i64,
    pub rows: Vec<(Vec<u8>, Record)>,
    /// None when prior membership or its association with these rows is unknown.
    pub exact: Option<ExactInputs>,
    pub known: Vec<(TestFileRef, Known)>,
    pub observed: Option<Value>,
    /// Merged module listings, independent of runtime observation.
    pub globs: Vec<GlobListings>,
}

pub enum Write<'a> {
    Revision(&'a Staged),
    Inventory(&'a Index),
    Results(&'a ResultBatch),
}

#[derive(PartialEq, Eq)]
enum State {
    Dirty,
    Discover,
    Fence,
    Key,
    Publish,
    Ready,
    Quiet,
}

pub struct WorktreeEngine {
    remote: remote::Remote,
    reg: Registration,
    worktree: String,
    config: Config,
    hosts: Vec<Host>,
    retiring: Vec<host::Worker>,
    probe: Option<host::Probe>,
    withdraw_next: bool,
    project_nodes: Vec<executable::Executable>,
    watch: Watch,
    deferred: Option<squeal_watch::Batch>,
    reconciling: bool,
    listing: Listing,
    ledger: Ledger,
    keying: Keying,
    outcomes: Outcomes,
    seeded: Vec<(String, PathId)>,
    scheduler: Scheduler,
    planner_wake: Option<u64>,
    inventory: Inventory,
    state: State,
    scan: Scan,
    invalidations: Vec<InvalidatedPath>,
    changed: HashSet<PathId>,
    affected: HashSet<FileId>,
    flight: Option<Flight>,
    pass: Option<PendingPass>,
    publishing: Option<Inventory>,
    token: u64,
    withdrawals: u64,
    sequence: u64,
    reschedule: HashSet<FileId>,
    now: u64,
    idle_since: Option<u64>,
    unused_since: Option<u64>,
    load_per_cpu: f64,
    hold: Option<u64>,
    last_loss: Option<String>,
    problem: Option<String>,
    retry_at: u64,
    events: u64,
    restart: bool,
}

impl WorktreeEngine {
    pub fn start(reg: Registration, seed: Seed, now: u64) -> io::Result<Self> {
        let env = &reg.env;
        if env.root().canonicalize()? != env.root()
            || reg.incarnation.is_empty()
            || !reg.cli.is_absolute()
            || !env.temp().is_dir()
        {
            return Err(io::Error::other(
                "need canonical root, absolute bundle path, existing temp and unique registration id",
            ));
        }
        let worktree = squeal_keys::files::worktree_id(text(env.root())?);
        let roots = TempRoots::new(&[
            text(env.temp())?,
            text(&env.temp().canonicalize()?)?,
            "/tmp",
        ]);
        let mut outcomes = Outcomes::new(&worktree, roots);
        let exact = match seed.exact {
            Some(inputs) if inputs.worktree == worktree && inputs.revision == seed.revision => {
                inputs.names
            }
            Some(_) => return Err(io::Error::other("foreign or stale exact input inventory")),
            None => Vec::new(),
        };
        let mut ledger = Ledger::restore_exact(seed.revision, seed.rows, exact)?;
        let mut seeded = Vec::new();
        for (file, known) in seed.known {
            if known.run.worktree != worktree {
                return Err(io::Error::other(format!("foreign seed for {file:?}")));
            }
            seeded.push((file.project.clone(), ledger.intern(file.path.as_bytes())?));
            outcomes.seed(&ledger, &file, known)?;
        }
        let mut keying = Keying::default();
        if let Some(v) = seed.observed {
            keying.learn(&mut ledger, &v)?;
        }
        keying.seed_globs(&mut ledger, &seed.globs)?;
        let listing = Listing::new(env, reg.git_timeout)?;
        let watch = Watch::start(env.root(), listing.watch_spec(&ledger)?, now)?;
        let config = Config::read(&reg)?;
        let scheduler = config.scheduler()?;
        Ok(Self {
            remote: remote::Remote::default(),
            reg,
            worktree,
            config,
            hosts: vec![],
            retiring: vec![],
            probe: None,
            withdraw_next: false,
            project_nodes: vec![],
            watch,
            deferred: None,
            reconciling: true,
            listing,
            ledger,
            keying,
            outcomes,
            seeded,
            scheduler,
            planner_wake: None,
            inventory: Inventory::default(),
            state: State::Dirty,
            scan: Scan::default(),
            invalidations: vec![],
            changed: HashSet::new(),
            affected: HashSet::new(),
            flight: None,
            pass: None,
            publishing: None,
            token: 0,
            withdrawals: 0,
            sequence: 0,
            reschedule: HashSet::new(),
            now,
            idle_since: None,
            unused_since: None,
            load_per_cpu: 0.,
            hold: None,
            last_loss: None,
            problem: None,
            retry_at: 0,
            events: 0,
            restart: false,
        })
    }
    pub fn worktree(&self) -> &str {
        &self.worktree
    }
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }
    pub fn reconcile(&mut self) {
        self.stop_probe();
        // A refresh cannot use discovery begun before this request. A pending
        // publication remains fenced by reconciling or its deferred full pass.
        if self.state != State::Publish {
            self.state = State::Dirty;
        }
        self.reconciling = true;
        self.watch.request_reconcile();
    }
    fn held(&self) -> bool {
        !self
            .ledger
            .head()
            .and_then(|h| h.unmerged.as_ref())
            .is_some_and(Vec::is_empty)
    }
    /// Stop with bounded cancel/close. An outstanding writer must be resolved separately.
    pub fn shutdown(mut self) -> io::Result<()> {
        let budget = self.reg.close_timeout;
        let start = std::time::Instant::now();
        self.remote.lookup.abort();
        if let Some(remote) = self.remote() {
            remote.begin_exit();
        }
        let cancel = self.cancel().and(self.retire_hosts());
        let logs = self
            .flight
            .filter(|_| self.outcomes.pending().is_none())
            .map(|f| f.logs);
        let closed =
            host::worker::shutdown(self.retiring, logs, budget.saturating_sub(start.elapsed()));
        self.remote
            .lookup
            .drain(budget.saturating_sub(start.elapsed()));
        let released = self
            .remote
            .handle
            .take()
            .map_or(Ok(()), |r| r.release().map_err(io::Error::other));
        cancel.and(closed).and(released)
    }
}
