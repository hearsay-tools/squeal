//! Lint providers: native `oxlint` and ESLint over the Node worker-host bridge.

pub mod eslint;
pub mod oxlint;

use crate::{
    core::{LintFinding, LintTool},
    store::{LintBackend, LintStore},
};
use squeal_keys::files::ObjectFormat;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

/// Reuse the current snapshot, rebuild the tool instance, or start a fresh host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LintRefresh {
    None,
    Instance,
    Thread,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintOff {
    pub off: String,
}
impl std::fmt::Display for LintOff {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.off)
    }
}
impl std::error::Error for LintOff {}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintDeclaration {
    pub tool: LintTool,
    pub tool_version: String,
    pub provider_version: i64,
    pub config_files: Vec<String>,
}
/// Git blob ids for a single path. An unobserved use matches no blob.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LintHeld {
    pub typescript: Option<String>,
    pub others: Vec<String>,
    pub unobserved: bool,
}
/// What the provider has loaded and read, including the program walk and its lookups.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LintEnvironment {
    pub closure: Vec<String>,
    pub packages: Vec<String>,
    pub program: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub held: BTreeMap<String, LintHeld>,
    pub walked: BTreeMap<String, String>,
    pub lookups: BTreeMap<String, String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintSnapshot {
    pub declaration: LintDeclaration,
    pub environment: LintEnvironment,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintFile {
    pub path: String,
    pub text: String,
    pub blob: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintFileInputs {
    /// Provider-specific per-file configuration, as JSON.
    pub config: String,
    /// Typed rules or a cross-file plugin require the program segment of the key.
    pub whole_program: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LintFileResult {
    Findings(Vec<LintFinding>),
    /// A timeout is retried once by the pass at the same key, never a provider strike.
    Unknown {
        unknown: String,
        timed_out: bool,
    },
    /// Its text is as before the call, but it was written during the call.
    Moved,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LintRunReport {
    pub environment: LintEnvironment,
    pub results: BTreeMap<String, LintFileResult>,
}

/// The pass releases the shared store before invoking a provider. No SQL scope spans a child.
pub type SharedLintStore = Arc<Mutex<LintStore>>;

/// Serialized per worktree. `inputs` can fail transiently without switching the provider off.
pub trait LintProvider {
    /// Called before open. Never retain a guard across provider work.
    fn use_lint_store(&mut self, store: SharedLintStore) {
        self.use_lint_backend(store);
    }
    /// Optional cache backing. The backend, not the provider, owns transactions.
    fn use_lint_backend(&mut self, _backend: Arc<dyn LintBackend>) {}
    /// Supply the revision inventory before open or any refresh. Return true
    /// when a warm worker must restart to cover a previously unseen folder.
    fn prepare_configs(&mut self, _files: &[(String, String)]) -> bool {
        false
    }
    fn open(&mut self, format: ObjectFormat) -> Result<LintDeclaration, LintOff>;
    fn refresh(&mut self, level: LintRefresh) -> Result<LintSnapshot, LintOff>;
    /// An absent path is not linted, distinct from an empty list of findings.
    fn inputs(&mut self, paths: &[String]) -> Result<BTreeMap<String, LintFileInputs>, String>;
    /// Recheck the provider's recorded folder search after a cache read or lint,
    /// before the pass accepts the answer. Providers without folder inputs need no proof.
    fn verify_configs(&self, _paths: &[&str]) -> Result<(), LintOff> {
        Ok(())
    }
    fn lint(&mut self, files: &[LintFile]) -> Result<LintRunReport, LintOff>;
    /// For a tool that starts anew for each lint call, the time limit of one.
    /// A warm worker gains nothing from larger parts and gives none.
    fn starts_anew(&self) -> Option<std::time::Duration> {
        None
    }
    /// While on, the pass asks for the files of a failed call again in small
    /// parts, and those count: a failure now does not help to switch the tool off.
    fn trial(&mut self, _on: bool) {}
    /// The paths of the worktree that the last call looked up without a read.
    fn asked(&self) -> std::collections::HashSet<String> {
        Default::default()
    }
    fn close(&mut self);
}

/// One provider's currently owned process, including short-lived CLI calls.
#[derive(Clone, Default)]
pub struct LivePid(Arc<Mutex<Option<PidProbe>>>);
type PidProbe = Box<dyn Fn() -> Option<u32> + Send + Sync>;
impl LivePid {
    fn observe(&self, group: &squeal_hosts::process::group::GroupProcess) {
        *self.0.lock().unwrap() = Some(Box::new(group.live_pid()));
    }
    pub fn get(&self) -> Option<u32> {
        self.0.lock().unwrap().as_ref()?()
    }
}
