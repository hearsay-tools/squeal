//! 021 D11-D19 and 026 D8. A runner lane is a live adapter, not a snapshot
//! of its first host. Reports and calls retain ordered protocol-1 JSON.
mod attempt;
mod compare;
mod computed;
mod env_files;
mod lifecycle;
mod outcome;
mod placement;
mod places;
mod planning;
mod proof;
mod reports;
mod settle;
mod sleep;
mod submit;
use crate::settings::RemoteTier;
pub use reports::*;
use squeal_json::{JsString, Object, Value, array, object};

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn paths(v: &Value) -> Vec<JsString> {
    list(v)
        .iter()
        .filter_map(Value::as_js_str)
        .cloned()
        .collect()
}
fn same(a: &Value, b: &Value) -> bool {
    a["project"] == b["project"] && a["path"] == b["path"]
}
fn contains(files: &[Value], file: &Value) -> bool {
    files.iter().any(|f| same(f, file))
}
fn set(v: &mut Value, key: &str, value: impl Into<Value>) {
    if let Value::Object(o) = v {
        o.insert(key, value)
    }
}
fn without(v: &Value, keys: &[&str]) -> Object {
    v.as_object()
        .into_iter()
        .flat_map(Object::iter)
        .filter(|(k, _)| !k.as_str().is_some_and(|s| keys.contains(&s)))
        .map(|(k, v)| (k, v.clone()))
        .collect()
}

pub fn remote_tier_of(options: &Value) -> RemoteTier {
    let lane = options["lane"].as_str().unwrap_or_default();
    if lane.starts_with("slow:") {
        RemoteTier::Slow
    } else if lane.starts_with("group:") {
        RemoteTier::Group
    } else if lane.starts_with("beside:") || options["background"].as_bool() != Some(true) {
        RemoteTier::Edit
    } else {
        RemoteTier::Background
    }
}
pub fn tiers_text(tiers: &[RemoteTier]) -> String {
    match tiers.split_last() {
        None => "background".into(),
        Some((last, [])) => last.to_string(),
        Some((last, front)) => format!(
            "{} and {last}",
            front
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}
use crate::{
    admission::AdmissionWait,
    blob_cache::{BlobCache, InstalledFingerprintCache},
    commands_there::{CommandsThere, command_route},
    connect::{Error, RemoteHost, Result},
    coverage::SharedRecord,
    disk_recheck::DiskRefusal,
    machine_share::{Clock, Log, SharedLane, SharedMachine},
    policy_remote::{PolicyReader, RemotePolicy},
    pool_router::{RouterSlot, Say},
    remote_key::{self, MachineCore},
    settings::{EnvironmentMode, Planning, RemoteLane, WhenLost},
    summary::{LaneReport, LaneState},
    tree_wire::{RemoteRecord, TestFileRef},
};
pub use planning::{PlanError, listing_line};
use squeal_wire::{HostValues, Method};
use squeal_worktree::WorktreeEnv;
use std::{
    path::PathBuf,
    sync::{
        Arc, Condvar, Mutex,
        atomic::{
            AtomicBool, AtomicU64,
            Ordering::{Acquire, Relaxed, Release},
        },
    },
    thread,
    time::Duration,
};

/// Takes the values of a remote host whose `testFiles` answer the lane returns.
pub type Listed = Arc<dyn Fn(&HostValues) + Send + Sync>;
/// The engine supplies the local adapter. No store transaction may span a call.
pub trait Adapter: Send + Sync {
    fn call(&self, method: Method, args: Vec<Value>) -> Result<Value>;
    fn run(&self, files: &[Value], run: &RunRequest) -> Result<Value>;
    /// One immutable sizing view for one admission ask (032-371 r4): every
    /// file and both `want` and `least` read the same widths, whatever a
    /// concurrent writer does meanwhile. Take a fresh one per ask. It must
    /// not hold a lock while it lives. The default answers the grant.
    fn tier_sizer(&self) -> TierSizer<'_> {
        Box::new(|_, grant| grant)
    }
    fn close(&self) -> Result<()> {
        Ok(())
    }
}
/// The workers one file runs with at a grant, from one view (`tier_sizer`).
pub type TierSizer<'a> = Box<dyn Fn(&Value, usize) -> usize + 'a>;
pub trait Permits: Send + Sync {
    fn away(&self);
    /// Wait until the run may go on here. None: it may not. Inside, the
    /// processes of its new grant; without one it keeps what it was sent with.
    fn back(&self, run: &RunRequest) -> Option<Option<usize>>;
    /// The planner counts this run as remote. What the lane would run here
    /// goes back to its queue instead (`returned` in the report, 032-551).
    fn queues(&self) -> bool {
        false
    }
    /// The planner starts files here that came back so. Do not send them.
    fn here(&self) -> bool {
        false
    }
    /// Whether this run's remote grant sizes the next remote backlog tier,
    /// with background runs (TS `lane.ts`: leased named batches, not edits).
    fn sizes_remote_grant(&self) -> bool {
        true
    }
}
#[derive(Clone)]
pub struct RunRequest {
    pub options: Value,
    pub logs: PathBuf,
    pub cancel: Arc<AtomicBool>,
    pub stop: Arc<AtomicBool>,
    /// Worker lifetime, not a cancellation request for this dispatch.
    pub shutdown: Arc<AtomicBool>,
    pub permits: Option<Arc<dyn Permits>>,
    /// Per-dispatch cancellation receipts, independent of the run report.
    pub delivered: Option<Arc<dyn Fn(bool) + Send + Sync>>,
}
impl RunRequest {
    pub fn new(options: Value, logs: PathBuf) -> Self {
        Self {
            options,
            logs,
            cancel: Arc::default(),
            stop: Arc::default(),
            shutdown: Arc::default(),
            permits: None,
            delivered: None,
        }
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Acquire) || self.stop.load(Acquire)
    }
    pub fn stopping(&self) -> bool {
        self.shutdown.load(Acquire)
    }
    fn interrupted(&self) -> bool {
        self.cancelled() || self.stopping()
    }
    fn record_delivered(&self, delivered: bool) {
        if let Some(record) = &self.delivered {
            record(delivered);
        }
    }
    // Only at a launch boundary: cancellation prevents this leg from running.
    fn abort_before_launch(&self) -> bool {
        if !self.cancelled() {
            return false;
        }
        self.record_delivered(true);
        true
    }
    fn id(&self) -> Result<&JsString> {
        self.options["runId"]
            .as_js_str()
            .ok_or_else(|| "missing runId".into())
    }
}
#[derive(Debug)]
pub enum ConnectError {
    Host(Error),
    Disk(DiskRefusal),
}
impl From<Error> for ConnectError {
    fn from(e: Error) -> Self {
        Self::Host(e)
    }
}
pub type Connector =
    Arc<dyn Fn(&AtomicBool) -> std::result::Result<RemoteHost, ConnectError> + Send + Sync>;
pub type Declared = Arc<dyn Fn(&Value, &JsString) -> Option<Vec<JsString>> + Send + Sync>;
/// For all rows of a reply at once: the paths of each that stay evidence.
pub type Observed = Arc<dyn Fn(&[Value]) -> Result<Vec<Vec<JsString>>> + Send + Sync>;
pub type Created = Arc<dyn Fn(&Value) -> Vec<JsString> + Send + Sync>;
pub type CoverageSink = Arc<dyn Fn(&JsString, &TestFileRef, SharedRecord) + Send + Sync>;
#[derive(Clone)]
pub struct Hooks {
    pub declared_inputs: Declared,
    pub created_by_run: Created,
    pub proven_observed: Observed,
    pub coverage: CoverageSink,
    pub outage_before: Arc<dyn Fn() -> bool + Send + Sync>,
    pub recovered: Arc<dyn Fn() + Send + Sync>,
}
impl Default for Hooks {
    fn default() -> Self {
        Self {
            declared_inputs: Arc::new(|_, _| None),
            created_by_run: Arc::new(|_| vec![]),
            proven_observed: Arc::new(|rows| Ok(rows.iter().map(|o| paths(&o["paths"])).collect())),
            coverage: Arc::new(|_, _, _| {}),
            outage_before: Arc::new(|| false),
            recovered: Arc::new(|| {}),
        }
    }
}
pub struct LaneOptions {
    pub env: Arc<WorktreeEnv>,
    pub config: RemoteLane,
    pub machine: MachineCore,
    pub version: String,
    pub runner: String,
    pub local: Arc<dyn Adapter>,
    pub here: Arc<dyn Adapter>,
    pub connect: Connector,
    pub policy: PolicyReader,
    pub host_policy: Option<Arc<dyn Fn() -> Value + Send + Sync>>,
    pub share: Option<Arc<SharedMachine>>,
    pub(crate) retry: crate::machine_share::ListingScope,
    pub slot: Option<Arc<RouterSlot>>,
    pub hooks: Hooks,
    pub verified: Arc<dyn Fn(&MachineCore) + Send + Sync>,
    /// `places::text`, across lanes and daemons.
    pub keep_places: Arc<dyn Fn(String) + Send + Sync>,
    pub kept_places: Arc<dyn Fn() -> Option<String> + Send + Sync>,
    pub listed: Listed,
    pub open_calls: crate::connect::OpenCalls,
    pub log: Log,
    pub note: Say,
    pub now: Clock,
    pub eager: bool,
    pub await_connect: bool,
    pub admit_every: Duration,
}
impl LaneOptions {
    pub fn new(
        env: Arc<WorktreeEnv>,
        config: RemoteLane,
        machine: MachineCore,
        local: Arc<dyn Adapter>,
        connect: Connector,
    ) -> Self {
        let root = env.root().to_owned();
        Self {
            env,
            config,
            machine,
            version: squeal_wire::BUNDLE_VERSION.into(),
            runner: "vitest".into(),
            here: local.clone(),
            local,
            connect,
            policy: Arc::new(move || squeal_policy::load_policy(&root)),
            host_policy: None,
            share: None,
            retry: Default::default(),
            slot: None,
            hooks: Hooks::default(),
            verified: Arc::new(|_| {}),
            keep_places: Arc::new(|_| {}),
            kept_places: Arc::new(|| None),
            listed: Arc::new(|_| {}),
            open_calls: Default::default(),
            log: Arc::new(|_| {}),
            note: Arc::new(|_, _| {}),
            now: Arc::new(crate::machine_share::now_ms),
            eager: true,
            await_connect: false,
            admit_every: Duration::from_millis(crate::admission::ADMIT_EVERY_MS),
        }
    }
}
struct Session {
    host: RemoteHost,
    closed: std::sync::OnceLock<Result<()>>,
    commands: Arc<CommandsThere>,
    core: Mutex<Option<Value>>,
}
impl Session {
    fn call<T>(&self, f: impl FnOnce(&RemoteHost) -> Result<T>) -> Result<T> {
        let result = f(&self.host);
        match self.host.lost() {
            Some(e) => Err(e.clone()),
            None => result,
        }
    }
    // Shutdown shares the duplex channel, not a lock held by a pending RPC.
    fn close(&self) -> Result<()> {
        self.closed.get_or_init(|| self.host.shutdown()).clone()
    }
}
struct State {
    report: LaneReport,
    comparing: Option<Arc<Session>>,
    session: Option<Arc<Session>>,
    commands: Option<Arc<CommandsThere>>,
    said: Option<JsString>,
    pending: Vec<Value>,
    failed: Vec<Value>,
    also_here: Vec<Value>,
    placed: Option<String>,
    since: i64,
    retry: i64,
    waiting_for_wake: bool,
    /// The try under way is one for a wait (`reach_for_wait`).
    for_wait: bool,
    failures: usize,
    not_run: usize,
    outage: bool,
    was_ready: bool,
    opened: bool,
    unlisted: bool,
    grant: Option<usize>,
    runs: usize,
    plans: usize,
    sleeping: bool,
    sleeping_core: Option<Value>,
    /// A try has no answer yet. It ends with the state that tells the answer,
    /// under the same lock: who asks on that news gets a try (032-1323).
    connecting: bool,
    /// Threads of tries, also those that still tell what came of theirs.
    trying: usize,
}
pub struct Lane {
    o: LaneOptions,
    state: Mutex<State>,
    changed: Condvar,
    closed: Arc<AtomicBool>,
    attempt: AtomicU64,
    blobs: Mutex<BlobCache>,
    installed: Mutex<InstalledFingerprintCache>,
    send: Mutex<()>,
    /// The env files that the log has named already (`env_files.rs`).
    unsent: Mutex<std::collections::HashSet<JsString>>,
}
fn shown(paths: &[JsString]) -> String {
    paths
        .iter()
        .take(5)
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
