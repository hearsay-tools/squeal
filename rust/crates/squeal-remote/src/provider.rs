//! Machine acquisition, reattachment and persistence contracts (026 D6, D15, D19; 029 D1).
pub use crate::machine_gone::MachineGone;
use crate::presence::machine_scope;
pub use crate::settings::providers::{PROVIDERS, provider_of, valid_target};
use crate::settings::{LaneStart, OnSlowDisk};
use squeal_json::{JsString, Object, Value};
use squeal_worktree::WorktreeEnv;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

/// The environment is an override, never an instruction to inherit the process environment.
/// The caller supplies its WorktreeEnv when absent. Never persist env or ssh in a record.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct SshTarget {
    pub destination: String,
    pub args: Vec<String>,
    pub ssh: Option<PathBuf>,
    pub env: Option<BTreeMap<OsString, OsString>>,
}

impl std::fmt::Debug for SshTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SshTarget")
            .field("destination", &self.destination)
            .field("ssh", &self.ssh)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RemotePlaces<S = String> {
    pub node: S,
    pub cache: S,
    pub tree: Option<S>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MachineCapabilities {
    pub has_git_repository: bool,
    pub sleep_on_idle: bool,
    pub ephemeral_host_key: bool,
}

pub const STATIC_CAPABILITIES: MachineCapabilities = MachineCapabilities {
    has_git_repository: false,
    sleep_on_idle: false,
    ephemeral_host_key: false,
};
pub const SLOT_PROVIDER: &str = "slot";

names!(ReleaseReason {
    Idle => "idle",
    DaemonExit => "daemon-exit",
    WorktreeRemoved => "worktree-removed",
    Unused => "unused",
});
/// v1 requires a string, not membership in the writer's known states.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MachineStatus {
    Awake,
    Sleeping,
    Detached,
    Deleting,
    Other(JsString),
}
impl MachineStatus {
    pub fn from_js(value: &JsString) -> Self {
        match value.as_str() {
            Some("awake") => Self::Awake,
            Some("sleeping") => Self::Sleeping,
            Some("detached") => Self::Detached,
            Some("deleting") => Self::Deleting,
            _ => Self::Other(value.clone()),
        }
    }
    pub fn to_js(&self) -> JsString {
        match self {
            Self::Awake => "awake".into(),
            Self::Sleeping => "sleeping".into(),
            Self::Detached => "detached".into(),
            Self::Deleting => "deleting".into(),
            Self::Other(s) => s.clone(),
        }
    }
}
names!(Sharing {
    Always => "always",
    Never => "never",
    WhenSleepsOnIdle => "when-sleeps-on-idle",
});

#[derive(Clone, Debug, PartialEq)]
pub struct MachineLease {
    pub worktree_id: JsString,
    pub worktree_root: JsString,
    pub scope: JsString,
    pub lease_seen_at: f64,
}

/// Normalized record. Fill legacy defaults at decode time, before collapsing absent/null lease.
#[derive(Clone, Debug, PartialEq)]
pub struct MachineRecord {
    pub provider: JsString,
    pub id: JsString,
    pub worktree_id: JsString,
    pub worktree_root: JsString,
    pub repository_key: JsString,
    pub destination: JsString,
    pub ssh_args: Vec<Value>,
    pub places: RemotePlaces<JsString>,
    pub capabilities: MachineCapabilities,
    pub state: Option<Value>,
    pub scope: Option<JsString>,
    pub status: MachineStatus,
    pub created_at: f64,
    pub last_used_at: f64,
    pub detached_at: Option<f64>,
    pub template: JsString,
    pub last_worktree_id: JsString,
    pub lease: Option<MachineLease>,
    pub pool: Option<JsString>,
    pub slot_index: Option<f64>,
    /// Original fields for a lossless registry read-modify-write (including future fields).
    pub original: Object,
}

/// Only an OS probe encodes the JS path to UTF-8. Never compare the encoded form.
pub(crate) fn probe_root<T>(root: &JsString, probe: impl FnOnce(&Path) -> T) -> T {
    probe(Path::new(root.to_string_lossy().as_ref()))
}

impl MachineRecord {
    pub fn shareable(&self) -> bool {
        self.provider
            .as_str()
            .is_some_and(|p| shareable(p, self.capabilities))
    }
}

/// Acquired machines retain this for later Git refresh diagnostics.
pub type MachineLog = std::sync::Arc<dyn Fn(&str) + Send + Sync>;

pub struct MachineRequest<'a> {
    pub repository_key: &'a str,
    pub worktree_id: &'a str,
    pub common_dir: &'a Path,
    pub remote_urls: &'a [String],
    pub node_version: &'a str,
    pub log: MachineLog,
    /// Also supplies the worktree root.
    pub env: &'a WorktreeEnv,
    pub cancelled: Option<&'a AtomicBool>,
    pub claimed: Option<&'a MachineRecord>,
    pub pool: Option<&'a str>,
    pub slot_index: Option<usize>,
}

/// A provider's static policy, usable without constructing a live provider.
#[derive(Clone, Copy)]
pub struct ProviderTraits {
    pub kind: &'static str,
    pub sharing: Sharing,
    pub start: LaneStart,
    pub on_slow_disk: OnSlowDisk,
    pub replace_on_slow_disk: bool,
    pub validate: fn(&Object) -> Result<(), String>,
    pub template: fn(&Object) -> String,
    pub template_from_state: fn(&Value) -> JsString,
}

impl ProviderTraits {
    pub fn shareable(&self, caps: MachineCapabilities) -> bool {
        match self.sharing {
            Sharing::Always => true,
            Sharing::WhenSleepsOnIdle => caps.sleep_on_idle,
            Sharing::Never => false,
        }
    }
}

pub fn shareable(provider: &str, capabilities: MachineCapabilities) -> bool {
    provider_of(provider).is_some_and(|p| p.shareable(capabilities))
}

pub fn machine_template(provider: &str, config: &Object) -> String {
    provider_of(provider)
        .map(|p| (p.template)(config))
        .unwrap_or_default()
}

pub fn template_from_state(provider: &str, state: Option<&Value>) -> JsString {
    provider_of(provider)
        .zip(state)
        .map(|(p, state)| (p.template_from_state)(state))
        .unwrap_or_default()
}

/// `MachineGone` can be downcast separately from transient failures.
pub type MachineResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub trait RemoteMachineProvider: Send + Sync {
    fn traits(&self) -> &ProviderTraits;
    fn acquire(
        &self,
        request: &MachineRequest<'_>,
        config: &Object,
    ) -> MachineResult<Box<dyn RemoteMachine>>;
    fn reattach(
        &self,
        record: &MachineRecord,
        config: &Object,
        env: &WorktreeEnv,
    ) -> Box<dyn RemoteMachine>;
}

pub trait RemoteTunnel: Send {
    fn target(&self) -> &SshTarget;
    fn close(&mut self) -> MachineResult<()>;
}

pub trait RemoteMachine: Send {
    fn id(&self) -> &str;
    fn provider(&self) -> &str;
    fn ssh(&self) -> &SshTarget;
    fn places(&self) -> &RemotePlaces;
    fn capabilities(&self) -> MachineCapabilities;
    fn state(&self) -> Option<&Value> {
        None
    }
    /// A changed SSH address must also be recorded after wake.
    fn wake(&mut self, cancelled: Option<&AtomicBool>) -> MachineResult<Option<SshTarget>>;
    fn sleep(&mut self) -> MachineResult<()>;
    fn release(
        &mut self,
        reason: ReleaseReason,
        cancelled: Option<&AtomicBool>,
    ) -> MachineResult<()>;
    fn git_current(&self) -> Option<bool> {
        None
    }
    fn sync_git(
        &mut self,
        _ssh: Option<&SshTarget>,
        _cancelled: Option<&AtomicBool>,
    ) -> Option<bool> {
        None
    }
}

pub fn record_of(
    machine: &dyn RemoteMachine,
    request: &MachineRequest<'_>,
    now: i64,
    template: Option<&str>,
) -> MachineRecord {
    let scope = machine_scope();
    let root = request.env.root();
    let state = machine.state();
    MachineRecord {
        provider: machine.provider().into(),
        id: machine.id().into(),
        worktree_id: request.worktree_id.into(),
        worktree_root: root.to_string_lossy().as_ref().into(),
        repository_key: request.repository_key.into(),
        destination: (&machine.ssh().destination).into(),
        ssh_args: machine.ssh().args.iter().map(Into::into).collect(),
        places: RemotePlaces {
            node: (&machine.places().node).into(),
            cache: (&machine.places().cache).into(),
            tree: machine.places().tree.as_ref().map(Into::into),
        },
        capabilities: machine.capabilities(),
        state: state.cloned(),
        scope: Some(scope.into()),
        status: MachineStatus::Awake,
        created_at: now as f64,
        last_used_at: now as f64,
        detached_at: None,
        template: template
            .map(JsString::from)
            .unwrap_or_else(|| template_from_state(machine.provider(), state)),
        last_worktree_id: request.worktree_id.into(),
        lease: Some(MachineLease {
            worktree_id: request.worktree_id.into(),
            worktree_root: root.to_string_lossy().as_ref().into(),
            scope: scope.into(),
            lease_seen_at: now as f64,
        }),
        pool: request.pool.map(JsString::from),
        slot_index: None,
        original: Object::new(),
    }
}
