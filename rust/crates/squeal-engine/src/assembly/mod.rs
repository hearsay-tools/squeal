//! Drive one worktree on its own loop. No transaction or shared dispatcher here.
mod asked;
mod by_run;
mod complete;
mod config;
mod confirm;
mod drive;
mod earlier;
mod early;
mod edit;
mod edit_moves;
pub use edit_moves::Move as EditMove;
mod executable;
mod first;
mod first_look;
mod folders;
mod gap;
mod gather;
pub use crate::listing::Folders;
pub use earlier::Unanswered;
pub use first_look::Installs;
pub use gap::{FailedRunner, NoRunner, Withheld};
pub use gather::Haste;
mod groups;
mod host;
mod in_place;
use host::{Host, Spec};
pub use host::{LocalCoverage, ProcessProject};
mod install_wait;
pub mod kit;
pub use install_wait::MissingInstall;
mod later;
mod learn;
pub use learn::Stands;
mod logs;
pub use logs::RunArchive;
mod look;
mod owed;
pub use owed::{Claimed, Handover};
mod plan;
mod quiet;
mod remote;
mod rest;
pub use rest::Rest;
mod run;
pub use remote::heals;
pub(crate) use remote::remote_reason;
mod saving;
mod scan;
mod second;
mod seldom;
mod shared_walks;
pub use second::Asked;
pub use shared_walks::{WalkPrint, WalkScope, WalkStore};
mod slots;
pub use slots::GroupSlot;
mod standing;
mod status;
mod stored;
mod times;
mod tsconfigs;
mod writer;
pub use run::{PendingRun, Unresolved};
pub use saving::Saving;
pub use standing::Standing;
pub use status::{Control, FileDetailView, FileStatus, FileView, Status, StatusView};

use crate::{
    keying::{GlobListings, Index, Keying, Observation},
    listing::{Listing, Pass},
    outcomes::{Known, Outcome, Outcomes, ResultBatch},
    paths::PathId,
    revision::{Ledger, Record, Staged},
};
use by_run::Moves;
use config::Config;
use plan::Inventory;
use run::Flight;
use scan::Scan;
use seldom::{Seldom, Why};
use squeal_json::{Value, object};
use squeal_keys::volatile::TempRoots;
use squeal_scheduler::{FileId, Origin, Phase, Placement, Scheduler};
use squeal_store::repos::TestFileRef;
pub use squeal_watch::Limit as WatchLimit;
use squeal_watch::Watch;
pub use squeal_wire::runner::CancelCause;
use squeal_wire::runner::{InvalidatedPath, Session};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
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

/// With the rest listed after it, an edit's own test is told 0.2 s sooner beside
/// 2,000 tests and 0.1 s sooner beside 1,000. Beside 500 the second listing
/// costs what it saves (the benchmark's project, 032-1076).
const LONG_LISTING: usize = 1_000;

pub struct Registration {
    pub env: WorktreeEnv,
    /// A verified private commit lease, not an editable registration.
    pub commit_tree: bool,
    pub cli: PathBuf,
    /// Explicit, trusted commands only. `requires.commands` is not execution permission.
    pub processes: Vec<ProcessProject>,
    /// Unique per registration, including after a restart. Prefix for durable run ids.
    pub incarnation: String,
    pub git_timeout: Duration,
    pub call_timeout: Duration,
    pub close_timeout: Duration,
    pub log_host: std::sync::Arc<dyn Fn(&str) + Send + Sync>,
    /// Called from another thread after each answer of a runner or a producer:
    /// the next step finds it. Without it the owner finds it at its next look.
    pub ring: squeal_wire::Ring,
    pub coverage_provider: Option<PathBuf>,
    pub background: Placement,
    pub promoted: Placement,
    /// A runner with no more test files than this is always listed whole. The
    /// first part of a longer listing costs a second round of its calls, about
    /// the time of so many walks (032-560).
    pub whole_listing: usize,
    /// Beside a published listing an edit's own tests go first when that leaves
    /// out more tests than this, even if all their walks are kept: every one of
    /// them gets a new key and a new row before the edit's first run (032-1076).
    pub long_listing: usize,
    /// How many threads one look at the files may use now, its own included. It
    /// is told how many workers of this worktree's runs have ended, but still
    /// hold their places.
    pub threads: std::sync::Arc<dyn Fn(usize) -> usize + Send + Sync>,
    /// Where the kernel counts the processes it ended for lack of memory.
    pub vmstat: PathBuf,
}
impl Registration {
    // Host teardown can outlive a Stop. Never give a missing receipt that
    // extra time, or let cancellation exceed an explicitly shorter close.
    fn cancel_timeout(&self) -> Duration {
        self.close_timeout.min(Duration::from_secs(2))
    }

    /// How long a run may take to end that is cut for other work or ran out of
    /// time. The Vitest host answers within 6.5 s, also when it has to kill
    /// workers (`src/runners/vitest/run.ts`). Giving up sooner costs that host
    /// and a listing of every test file (032-776).
    fn cut_timeout(&self) -> Duration {
        Duration::from_secs(10)
    }

    fn grace(&self, cause: CancelCause) -> Duration {
        match cause {
            CancelCause::Supersession | CancelCause::Backlog | CancelCause::Yield => {
                self.cut_timeout()
            }
            _ => self.cancel_timeout(),
        }
    }

    pub fn new(env: WorktreeEnv, cli: PathBuf, incarnation: String) -> Self {
        Self {
            env,
            commit_tree: false,
            cli,
            processes: vec![],
            incarnation,
            git_timeout: Duration::from_secs(5),
            call_timeout: Duration::from_secs(30),
            close_timeout: Duration::from_secs(5),
            log_host: std::sync::Arc::new(|_| {}),
            ring: std::sync::Arc::new(|| {}),
            coverage_provider: None,
            background: Placement::Local,
            promoted: Placement::Local,
            whole_listing: 200,
            long_listing: LONG_LISTING,
            threads: std::sync::Arc::new(|_| 1),
            vmstat: "/proc/vmstat".into(),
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
    /// The published keys of these files stand. The store took them for names
    /// that are nowhere here (`Keying::nowhere`), and is to hold them again.
    /// No list of the index has those names: every copy of one takes them now.
    Kept(&'a Index, &'a [Stands]),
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
    slots: slots::Slots,
    claim_before_send: bool,
    /// No run starts any more (`stop_runs`).
    stopping: bool,
    kit: Option<Box<kit::KitTrace>>,
    remote: remote::Remote,
    reg: Registration,
    temp: std::fs::File,
    worktree: String,
    config: Config,
    hosts: Vec<Host>,
    retiring: Vec<host::Worker>,
    probe: Option<host::Probe>,
    /// For the runs that have ended.
    proving: Option<host::Proving>,
    gate: install_wait::Gate,
    withdraw_next: bool,
    /// A forced pass took every key since the last publication.
    bare: bool,
    project_nodes: Vec<executable::Executable>,
    watch: Watch,
    deferred: Option<squeal_watch::Batch>,
    reconciling: bool,
    next_merge_poll: u64,
    listed: asked::Listed,
    /// The next scan follows only new runtime inputs, not doubt about the graph.
    regrown: bool,
    /// The revision at which a file last changed while it was being keyed.
    raced: Option<i64>,
    listing: Listing,
    ledger: Ledger,
    keying: Keying,
    outcomes: Outcomes,
    seeded: Vec<(String, PathId)>,
    /// The files whose result the start brought back (`plan/evidence.rs`).
    restored: HashSet<(String, PathId)>,
    /// Unfinished work owed across a restart (032-394, `owed.rs`).
    owed: HashMap<TestFileRef, owed::Debt>,
    /// New failures whose file runs once more, by the key they failed at
    /// (`second.rs`).
    second: Vec<(TestFileRef, String)>,
    /// To look up in the store with the next keys, moved or not (`learn.rs`).
    look: HashSet<TestFileRef>,
    /// A listing to take imported observations, not an edit (032-1120).
    import_at: Option<i64>,
    /// The same, for what other worktrees stored meanwhile (`later.rs`).
    later: later::Later,
    scheduler: Scheduler,
    /// Background runs that an edit cuts at the next step (`early.rs`).
    yields: Vec<squeal_scheduler::RunId>,
    planner_wake: Option<u64>,
    /// The last plan was refused a grant, and the last step made a plan.
    asking: bool,
    planned: bool,
    inventory: Inventory,
    installs: plan::Installs,
    state: State,
    scan: Scan,
    /// Those that the worktrees of the clone share.
    walks: shared_walks::Walks,
    cache: scan::Cache,
    invalidations: Vec<InvalidatedPath>,
    changed: HashSet<PathId>,
    /// A tentative inventory left some of `changed` for the next one.
    carried: bool,
    earlier: earlier::Earlier,
    moves: earlier::Moves,
    edit_moves: edit_moves::Moves,
    first: first::First,
    times: times::Times,
    affected: HashSet<FileId>,
    // The front flight owns any pending result write. Another may finish
    // while it waits, but can move to the front only after that exact ack.
    flights: Vec<Flight>,
    // Only the local Vitest lane has a reusable second session. It never
    // participates in discovery, and expires before any new scan.
    parked_beside: Option<(squeal_scheduler::Lane, Host)>,
    pass: Option<PendingPass>,
    /// The last such pass that was accepted since the keys were published.
    switched: Option<crate::keying::Head>,
    publishing: Option<Inventory>,
    /// See `Write::Kept`.
    kept: Option<learn::Kept>,
    token: u64,
    withdrawals: u64,
    /// The numbers of the comparisons in this rest, each with `withdrawals` then.
    rest_numbers: Vec<(i64, u64)>,
    /// The Node that the JS hosts were, when one last rested.
    program: Option<executable::Stamp>,
    /// `withdrawals` at the last publication, until its keys are in doubt.
    stands: Option<u64>,
    /// Files whose inputs another worktree extended since that publication.
    grown: HashSet<FileId>,
    /// Of these, the files for which a peer actually reported new reads.
    peer_growth: HashSet<FileId>,
    sequence: u64,
    /// What waited or ran when the settings changed, and how.
    reschedule: HashMap<FileId, Origin>,
    now: u64,
    idle_since: Option<u64>,
    unused_since: Option<u64>,
    load_per_cpu: f64,
    hold: Option<u64>,
    last_loss: Option<String>,
    remarks: Vec<String>,
    /// The folders that `remarks` named.
    shut: HashSet<Vec<u8>>,
    problem: Option<String>,
    /// `Control::look_failed`: from the first that fails until one is taken in.
    look_failed: bool,
    /// Runners with no listing because they failed, by host part.
    gaps: BTreeMap<usize, gap::Gap>,
    /// Parts that must not start: their project's own Node is not verified.
    barred: HashSet<usize>,
    /// Why no runner can be configured at all.
    unlisted: Option<String>,
    linked: folders::Linked,
    listing_failures: u64,
    retry_at: u64,
    /// When to ask the lanes that listed nothing whether a try has a prospect.
    ask_at: u64,
    /// The earliest next try when something asks for one.
    retry_from: u64,
    /// Discoveries that failed one after another.
    failures: u32,
    looks: look::Looks,
    seldom: seldom::Seldom,
    gather: gather::Gather,
    events: u64,
    restart: bool,
    /// None if it could not be read, so nothing is known of it.
    began: Option<first_look::Began>,
    /// What the keys were made with that a start found, until it has its own.
    before: Option<Installs>,
    /// The same of the folders whose names they have (032-1272).
    listed_before: Option<Folders>,
    /// When to compare that again, and after what pause (`installs_stand`).
    compared: std::cell::Cell<Option<(u64, u64)>>,
    /// Ends what a killed daemon left in this worktree. The first run waits.
    remains: Option<std::thread::JoinHandle<()>>,
}

impl WorktreeEngine {
    pub fn start(reg: Registration, mut seed: Seed, now: u64) -> io::Result<Self> {
        let observed = seed.observed.take();
        let globs = std::mem::take(&mut seed.globs);
        Self::start_shared(reg, seed, now, observed.as_ref(), &globs)
    }

    /// Like `start`, borrowing the shared part of the same snapshot instead
    /// of copying it into each worktree's seed.
    pub fn start_shared(
        reg: Registration,
        seed: Seed,
        now: u64,
        observed: Option<&Value>,
        globs: &[GlobListings],
    ) -> io::Result<Self> {
        if seed.observed.is_some() || !seed.globs.is_empty() {
            return Err(io::Error::other("two sources of seed observations"));
        }
        let env = &reg.env;
        trace_beside(env.root());
        if env.root().canonicalize()? != env.root()
            || reg.incarnation.is_empty()
            || !reg.cli.is_absolute()
            || !env.temp().is_dir()
        {
            return Err(io::Error::other(
                "need canonical root, absolute bundle path, existing temp and unique registration id",
            ));
        }
        let temp = std::fs::File::open(env.temp())?;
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
        if let Some(v) = observed {
            keying.learn(&mut ledger, v)?;
        }
        keying.seed_globs(&mut ledger, globs)?;
        let listing = Listing::new(env, reg.git_timeout)?;
        let subscribe = if reg.commit_tree {
            Watch::commit
        } else {
            Watch::start
        };
        let watch = subscribe(env.root(), listing.watch_spec(&ledger)?, now)?;
        let config = Config::read(&reg).map_err(NoRunner::wrap)?;
        let scheduler = config.scheduler().map_err(NoRunner::wrap)?;
        let root = env.root().to_owned();
        let remains = std::thread::Builder::new()
            .name("test leftovers".into())
            .spawn(move || squeal_wire::leftovers::end_of_dead_daemons(&root))?;
        Ok(Self {
            slots: slots::Slots::default(),
            claim_before_send: false,
            stopping: false,
            kit: None,
            remote: remote::Remote::default(),
            reg,
            temp,
            worktree,
            config,
            hosts: vec![],
            retiring: vec![],
            probe: None,
            proving: None,
            gate: Default::default(),
            withdraw_next: false,
            bare: true,
            project_nodes: vec![],
            watch,
            deferred: None,
            reconciling: true,
            next_merge_poll: 0,
            listed: Default::default(),
            regrown: false,
            raced: None,
            listing,
            ledger,
            keying,
            outcomes,
            restored: seeded.iter().cloned().collect(),
            seeded,
            owed: HashMap::new(),
            second: vec![],
            look: HashSet::new(),
            import_at: None,
            later: Default::default(),
            scheduler,
            yields: vec![],
            planner_wake: None,
            asking: false,
            planned: false,
            inventory: Inventory::default(),
            installs: Default::default(),
            state: State::Dirty,
            scan: Scan::default(),
            walks: shared_walks::Walks::default(),
            cache: scan::Cache::default(),
            invalidations: vec![],
            changed: HashSet::new(),
            carried: false,
            earlier: Default::default(),
            moves: Default::default(),
            edit_moves: Default::default(),
            first: Default::default(),
            times: Default::default(),
            affected: HashSet::new(),
            flights: vec![],
            parked_beside: None,
            pass: None,
            switched: None,
            publishing: None,
            kept: None,
            token: 0,
            withdrawals: 0,
            rest_numbers: vec![],
            program: None,
            stands: None,
            grown: HashSet::new(),
            peer_growth: HashSet::new(),
            sequence: 0,
            reschedule: HashMap::new(),
            now,
            idle_since: None,
            unused_since: None,
            load_per_cpu: 0.,
            hold: None,
            last_loss: None,
            remarks: vec![],
            shut: HashSet::new(),
            problem: None,
            look_failed: false,
            gaps: BTreeMap::new(),
            barred: HashSet::new(),
            unlisted: None,
            linked: Default::default(),
            listing_failures: 0,
            retry_at: 0,
            ask_at: u64::MAX,
            retry_from: 0,
            failures: 0,
            looks: look::Looks::default(),
            seldom: Default::default(),
            gather: Default::default(),
            events: 0,
            restart: false,
            began: None,
            before: None,
            listed_before: None,
            compared: Default::default(),
            remains: Some(remains),
        })
    }
    pub fn worktree(&self) -> &str {
        &self.worktree
    }
    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }
    pub fn reconcile(&mut self) {
        self.start_over();
        self.watch.request_reconcile();
    }
    /// Only because a run ended. The same look, but it shortens no pause of the
    /// regular ones (`seldom`).
    fn reconcile_for_run(&mut self) {
        self.start_over();
        self.watch.look_after_run();
    }
    fn start_over(&mut self) {
        self.stop_probe();
        // A refresh cannot use discovery begun before this request. A pending
        // publication remains fenced by reconciling or its deferred full pass.
        if self.state != State::Publish {
            self.state = State::Dirty;
        }
        self.reconciling = true;
        self.regrown = false;
    }
    fn held(&self) -> bool {
        !self
            .ledger
            .head()
            .and_then(|h| h.unmerged.as_ref())
            .is_some_and(Vec::is_empty)
    }
}

/// Only for the probe of 032-1394: to `trace` beside the worktree, if it is there.
static TRACE: std::sync::OnceLock<(std::time::Instant, std::fs::File)> = std::sync::OnceLock::new();
fn trace_beside(root: &Path) {
    let at = std::env::var_os("TRACE_1394").map(PathBuf::from);
    let at = at.or_else(|| Some(root.parent()?.join("trace")));
    let file = at.and_then(|at| std::fs::OpenOptions::new().append(true).open(at).ok());
    if let Some(file) = file {
        let _ = TRACE.set((std::time::Instant::now(), file));
    }
}
pub(crate) fn trace(line: impl FnOnce() -> String) {
    use std::io::Write as _;
    if let Some((since, file)) = TRACE.get() {
        let line = format!("{:8.3} {}\n", since.elapsed().as_secs_f64(), line());
        let _ = (&*file).write_all(line.as_bytes());
    }
}
impl WorktreeEngine {
    fn state_name(&self) -> &'static str {
        match self.state {
            State::Dirty => "dirty",
            State::Discover => "discover",
            State::Fence => "fence",
            State::Key => "key",
            State::Publish => "publish",
            State::Ready => "ready",
            State::Quiet => "quiet",
        }
    }
}
