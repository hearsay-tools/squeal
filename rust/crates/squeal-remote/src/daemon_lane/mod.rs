//! Daemon-facing assembly (021 D19, 026 D19-D29). All callbacks can run on a
//! lane, pool or machine thread. Store callbacks must open short transactions;
//! never lend a transaction to the adapter or hold one over a remote call.
mod factory;
mod host;
mod pool;
mod runner;
use crate::{
    connect::{self, Launch, Result},
    disk_check::{DiskProbe, probe_disk},
    dormant::{dormant_line, dormant_machine, runners_used},
    exec_host::{ExecBeginOutcome, ExecEndOutcome, ExecLanes, ExecTree, open_exec_tree},
    lane::{Adapter, Hooks, Lane, LaneOptions, PlanError, RunRequest, tiers_text},
    machine_share::{
        self, Clock, Live, Log, ShareOptions, SharedMachine, SleepOutcome, share_machine,
    },
    policy_remote::*,
    pool_router::*,
    pools::{LanePool, RemotePool},
    registry::{places_meta_key, record_verified_machine, verified_reader},
    remote_key::{self, MachineCore},
    settings::*,
    summary::*,
};
pub use factory::{configured_remote, create_daemon_remote, create_daemon_remote_deferred};
pub use pool::Pool;
pub use runner::{LaneSpec, Runner};
use squeal_json::{JsString, Value, array, object};
use squeal_wire::{HostRunner, Method};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, OnceLock, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
pub const REMOTE_TOPIC: &str = "remote-lane";
pub const REMOTE_SETTINGS_TOPIC: &str = "remote-settings";
pub const REMOTE_REPOSITORY_TOPIC: &str = "remote-lane:repository";
pub const REMOTE_COMMANDS_TOPIC: &str = "remote-lane:commands";
pub const REMOTE_DISK_TOPIC: &str = "remote-lane:disk";
pub type ReadText = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
pub type Probe = Arc<dyn Fn(&Launch) -> std::result::Result<DiskProbe, String> + Send + Sync>;
pub type StartHost =
    Arc<dyn Fn(connect::RemoteHostOptions) -> Result<connect::RemoteHost> + Send + Sync>;
pub type OpenExec = Arc<dyn Fn(&Launch) -> Result<ExecTree> + Send + Sync>;
pub struct DaemonOptions {
    pub env: Arc<WorktreeEnv>,
    pub common_dir: PathBuf,
    /// The Node here. Its owner replaces it when the Node moves (032-1275): a
    /// lane that is bound after that compares with the new one.
    pub machine: Arc<Mutex<MachineCore>>,
    pub cli: Option<PathBuf>,
    pub policy: PolicyReader,
    pub note: Say,
    pub last_note: ReadText,
    pub get_meta: ReadText,
    pub set_meta: Arc<dyn Fn(String, String) + Send + Sync>,
    pub log: Log,
    /// `RouterOptions::failed`.
    pub failed: Log,
    pub hooks: Hooks,
    pub on_bound: Arc<dyn Fn() + Send + Sync>,
    pub now: Clock,
    pub daemon_live: Option<Live>,
    pub heartbeat: Duration,
    pub lease_retry: Duration,
    pub deadlines: connect::Deadlines,
    pub nice: u8,
    pub probe: Probe,
    pub start_host: StartHost,
    pub open_exec: OpenExec,
}
impl DaemonOptions {
    pub fn new(
        env: Arc<WorktreeEnv>,
        common_dir: PathBuf,
        machine: MachineCore,
        cli: Option<PathBuf>,
    ) -> Self {
        let root = env.root().to_owned();
        Self {
            env,
            common_dir,
            machine: Arc::new(Mutex::new(machine)),
            cli,
            policy: Arc::new(move || load_policy(&root)),
            note: Arc::new(|_, _| {}),
            last_note: Arc::new(|_| None),
            get_meta: Arc::new(|_| None),
            set_meta: Arc::new(|_, _| {}),
            log: Arc::new(|_| {}),
            failed: Arc::new(|_| {}),
            hooks: Hooks::default(),
            on_bound: Arc::new(|| {}),
            now: Arc::new(machine_share::now_ms),
            daemon_live: None,
            heartbeat: Duration::from_millis(crate::lease::HEARTBEAT_MS as u64),
            lease_retry: Duration::from_millis(crate::lease_wait::LEASE_RETRY_MS),
            deadlines: connect::Deadlines::default(),
            nice: 10,
            probe: Arc::new(|l| probe_disk(&l.env, &l.target, &l.places, l.limit())),
            start_host: Arc::new(connect::start_remote_host),
            open_exec: Arc::new(open_exec_tree),
        }
    }
    fn say(&self, text: &str, topic: &str) {
        if (self.last_note)(topic).as_deref() != Some(text) {
            (self.note)(text, topic)
        }
    }
}

/// What a run would meet on the machine. The texts say which machine and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    /// A lane is connecting.
    Trying,
    /// The last try of a lane did not reach the machine, and none goes on.
    Lost(String),
    /// The machine answered the last try, and does not take our work.
    Refused(String),
    /// Connected, or asleep and not asked yet.
    Open,
}

pub enum DaemonRemote {
    Legacy(Arc<Pool>),
    Stack(PoolRouter<Pool>),
}
impl DaemonRemote {
    pub fn wrap(&self, spec: LaneSpec) -> Runner {
        Runner::wrap(self, spec)
    }
    pub fn dormant(&self) -> bool {
        match self {
            Self::Legacy(p) => p.dormant(),
            Self::Stack(r) => r.dormant(),
        }
    }
    pub fn start_walk(&self) {
        if let Self::Stack(r) = self {
            r.start_walk()
        }
    }
    pub fn wake(&self) {
        match self {
            Self::Legacy(p) => p.wake(),
            Self::Stack(r) => r.wake(),
        }
    }
    pub fn waits_for_lease(&self) -> bool {
        matches!(self,Self::Stack(r) if r.waits_for_lease())
    }
    /// The stack router's walk, in one read; a legacy pool has none.
    pub fn cut(&self) -> Option<crate::pool_router::WalkCut> {
        match self {
            Self::Legacy(_) => None,
            Self::Stack(r) => Some(r.cut()),
        }
    }
    /// `cut` after the walk, or at exit; `None` for a legacy pool.
    pub fn settled_cut(&self) -> Option<crate::pool_router::WalkCut> {
        match self {
            Self::Legacy(_) => None,
            Self::Stack(r) => Some(r.settled_cut()),
        }
    }
    pub fn settled(&self) {
        if let Self::Stack(r) = self {
            r.settled()
        }
    }
    pub fn why(&self) -> Option<String> {
        match self {
            Self::Legacy(_) => None,
            Self::Stack(r) => r.why(),
        }
    }
    pub fn summary(&self) -> String {
        match self {
            Self::Legacy(p) => p.summary(),
            Self::Stack(r) => r.summary(),
        }
    }
    pub fn kept_eager_by(&self) -> Option<RemoteRunner> {
        match self {
            Self::Legacy(p) => p.kept_eager_by(),
            Self::Stack(_) => None,
        }
    }
    pub fn reach_now(&self) {
        if let Some(machine) = self.shared_machine() {
            machine.renew_wakes();
        }
        match self {
            Self::Legacy(p) => p.reach_now(),
            Self::Stack(r) => r.reach_now(),
        }
    }
    /// What a run would meet there now.
    pub fn reach(&self) -> Reach {
        match self {
            Self::Legacy(p) => p.reach(),
            Self::Stack(r) => r.remote().map_or(Reach::Open, |p| p.reach()),
        }
    }
    fn shared_machine(&self) -> Option<Arc<SharedMachine>> {
        match self {
            Self::Legacy(p) => Some(p.share.clone()),
            Self::Stack(r) => r.remote().map(|p| p.share.clone()),
        }
    }
    /// A request woke the machine, or tried to, and no lane has connected yet.
    pub fn wake_failed(&self) -> bool {
        self.shared_machine().is_some_and(|m| m.wake_failed())
    }
    /// Only edits and explicit requests, not another poll of discovery.
    pub fn request_wake_retry(&self) {
        if let Some(machine) = self.shared_machine() {
            machine.request_wake_retry();
        }
    }
    pub fn may_wake(&self) -> bool {
        self.shared_machine().is_some_and(|m| m.may_wake())
    }
    pub fn wake_retry_in(&self) -> Option<u64> {
        self.shared_machine()?.wake_retry_in()
    }
    pub fn listing_retry(&self) -> Option<Arc<machine_share::ListingRetry>> {
        machine_share::ListingRetry::begin(self.shared_machine())
    }
    pub fn sleep_remote(&self) -> Result<SleepOutcome> {
        match self {
            Self::Legacy(p) => p.share().sleep(),
            Self::Stack(r) => r.sleep_remote(),
        }
    }
    pub fn begin_exit(&self) {
        match self {
            Self::Legacy(p) => p.begin_exit(),
            Self::Stack(r) => r.begin_exit(),
        }
    }
    pub fn release(&self) -> Result<()> {
        match self {
            Self::Legacy(p) => p.release(),
            Self::Stack(r) => r.release(),
        }
    }
    pub fn exec_begin(&self, token: impl Into<JsString>) -> Result<ExecBeginOutcome> {
        match self {
            Self::Legacy(p) => p.execs.begin(token),
            Self::Stack(r) => r.exec_begin(token),
        }
    }
    pub fn exec_end(&self, token: impl Into<JsString>) -> ExecEndOutcome {
        match self {
            Self::Legacy(p) => p.execs.end(token),
            Self::Stack(r) => r.exec_end(token),
        }
    }
    pub fn exec_reconcile(&self, live: &HashSet<JsString>) {
        match self {
            Self::Legacy(p) => p.execs.reconcile(live),
            Self::Stack(r) => r.exec_reconcile(live),
        }
    }
    /// The release runs even if the runner's close failed.
    pub fn close_with(&self, close: impl FnOnce() -> Result<()>) -> Result<()> {
        self.begin_exit();
        close().and(self.release())
    }
}
