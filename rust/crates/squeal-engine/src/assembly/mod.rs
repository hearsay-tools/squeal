//! Drive one worktree on its own loop. No transaction or shared dispatcher here.
mod config;
mod drive;
mod plan;
mod run;
mod scan;
mod writer;

use crate::{
    keying::{Identity, Index, Keying, Observation},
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

/// One trusted snapshot. Observations are merged `observed`/`environmentObserved`.
#[derive(Default)]
pub struct Seed {
    pub revision: i64,
    pub rows: Vec<(Vec<u8>, Record)>,
    pub known: Vec<(TestFileRef, Known)>,
    pub observed: Option<Value>,
}

pub enum Write<'a> {
    Revision(&'a Staged),
    Inventory(&'a Index),
    Results(&'a ResultBatch),
}

#[derive(Debug)]
pub struct Status {
    pub revision: i64,
    pub ready: bool,
    pub problem: Option<String>,
    pub last_loss: Option<String>,
    pub running: bool,
    pub files: Vec<FileStatus>,
    pub hosts: Vec<i64>,
    pub events: u64,
    pub idle_due: bool,
}
#[derive(Debug)]
pub struct FileStatus {
    pub file: TestFileRef,
    pub key: String,
    /// Evidence at this key, not necessarily passing evidence.
    pub current: bool,
    pub known: Option<Known>,
    pub phase: Option<Phase>,
}

#[derive(PartialEq, Eq)]
enum State {
    Dirty,
    Discover,
    Fence,
    Key,
    Publish,
    Ready,
}

pub struct WorktreeEngine {
    reg: Registration,
    worktree: String,
    config: Config,
    hosts: Vec<Session>,
    watch: Watch,
    deferred: Option<squeal_watch::Batch>,
    reconciling: bool,
    listing: Listing,
    ledger: Ledger,
    keying: Keying,
    outcomes: Outcomes,
    scheduler: Scheduler,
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
    sequence: u64,
    reschedule: HashSet<FileId>,
    now: u64,
    idle_since: Option<u64>,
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
        let mut ledger = Ledger::restore(seed.revision, seed.rows)?;
        for (file, known) in seed.known {
            ledger.intern(file.path.as_bytes())?;
            outcomes.seed(&ledger, &file, known)?;
        }
        let mut keying = Keying::default();
        if let Some(v) = seed.observed {
            keying.learn(&mut ledger, &v)?;
        }
        let listing = Listing::new(env, reg.git_timeout)?;
        let watch = Watch::start(env.root(), listing.watch_spec(&ledger)?, now)?;
        let config = Config::read(&reg)?;
        let scheduler = config.scheduler()?;
        Ok(Self {
            reg,
            worktree,
            config,
            hosts: vec![],
            watch,
            deferred: None,
            reconciling: true,
            listing,
            ledger,
            keying,
            outcomes,
            scheduler,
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
            sequence: 0,
            reschedule: HashSet::new(),
            now,
            idle_since: None,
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
        self.reconciling = true;
        self.watch.request_reconcile();
    }
    pub fn set_idle(&mut self, idle: bool) {
        self.scheduler.set_idle(idle);
        if idle {
            self.idle_since.get_or_insert(self.now);
        } else {
            self.idle_since = None;
        }
    }
    fn idle_deadline(&self) -> Option<u64> {
        let since = self.idle_since?;
        let (idle, _) = squeal_policy::worktree_exits(&self.config.loaded.policy);
        Some(since.saturating_add((idle * 60_000.).ceil() as u64))
    }
    pub fn status(&self) -> Status {
        let ready = self.problem.is_none()
            && self.pass.is_none()
            && self.deferred.is_none()
            && !self.reconciling
            && !self.restart
            && self.state == State::Ready
            && !self.held()
            && self.hosts.iter().all(|h| h.lost().is_none());
        let mut files = vec![];
        for (id, file) in self.inventory.files(&self.ledger) {
            let key = self.inventory.key(&self.ledger, &file).to_owned();
            let known = self.outcomes.known(&self.ledger, &file).cloned();
            let phase = self.scheduler.state(id).map(|(_, phase)| phase);
            let current = ready
                && phase == Some(Phase::Settled)
                && known.as_ref().is_some_and(|k| plan::trusted(k, &key));
            files.push(FileStatus {
                file,
                key,
                current,
                known,
                phase,
            });
        }
        Status {
            revision: self.ledger.number(),
            ready,
            problem: self.problem.clone(),
            last_loss: self.last_loss.clone(),
            running: self.flight.is_some(),
            files,
            hosts: self.hosts.iter().map(|h| h.started().host.pid).collect(),
            events: self.events,
            idle_due: self.idle_deadline().is_some_and(|d| d <= self.now)
                && self.flight.is_none()
                && self.pending().is_none(),
        }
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
        if let Some(f) = &mut self.flight
            && f.active()
        {
            f.stop(&mut self.hosts, false, self.reg.close_timeout)?;
        }
        for host in self.hosts {
            host.close(self.reg.close_timeout)
                .map_err(io::Error::other)?;
        }
        Ok(())
    }
}
