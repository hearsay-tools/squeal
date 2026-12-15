//! Lint providers: native `oxlint` and ESLint over the Node worker-host bridge.

pub mod eslint;
pub mod oxlint;

use crate::{
    core::{LintFinding, LintTool},
    store::LintStore,
};
use squeal_keys::files::ObjectFormat;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LintHeld {
    pub typescript: Option<String>,
    pub others: Vec<String>,
    pub unobserved: bool,
}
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
    pub config: String,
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
    fn use_lint_store(&mut self, _store: SharedLintStore) {}
    fn open(&mut self, format: ObjectFormat) -> Result<LintDeclaration, LintOff>;
    fn refresh(&mut self, level: LintRefresh) -> Result<LintSnapshot, LintOff>;
    fn inputs(&mut self, paths: &[String]) -> Result<BTreeMap<String, LintFileInputs>, String>;
    fn lint(&mut self, files: &[LintFile]) -> Result<LintRunReport, LintOff>;
    fn close(&mut self);
}
