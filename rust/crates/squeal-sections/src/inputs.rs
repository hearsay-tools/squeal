//! Plain inputs other rows compute (spec 032 Wave 2b, shared rules): the daemon view of row
//! 032-12, the header of row 032-13, the policy of row 032-11. Row 032-08 fills them from the
//! real values.

/// The daemon's state as `statusView` gives it (`DaemonLiveness.state`); the sections read only
/// whether it is alive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonState {
    Alive,
    /// Any other state (`late`, `starting`, `dead`, `none`, ...).
    NotAlive,
}

impl DaemonState {
    pub fn is_alive(self) -> bool {
        self == DaemonState::Alive
    }
}

/// The header's facts the sections read (`StatusHeader`, row 032-13).
#[derive(Debug, Clone, PartialEq)]
pub struct HeaderFacts {
    /// `header.revision`: the latest revision's number; `None` before the first.
    pub revision: Option<f64>,
    /// `header.testFilesListed`; `None` where the header leaves it out.
    pub test_files_listed: Option<bool>,
}

/// One test file's states as `WorktreeStates.files` tallies them (`FileStates.all`, row 032-13).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileTally {
    /// How many states the file has.
    pub count: i64,
    /// Of them, `pending` ones.
    pub pending: i64,
    /// Of them, `unknown` ones.
    pub unknown: i64,
}

/// One of `WorktreeStates.notable` (a failure, an unknown state, a global setup's), with the
/// members the sections read.
#[derive(Debug, Clone, PartialEq)]
pub struct NotableState {
    /// `check.kind`: `test`, `file` or `setup`.
    pub kind: String,
    pub project: String,
    /// `check.testPath`.
    pub test_path: String,
    /// `pass`, `fail`, `skip` or `unknown`.
    pub outcome: String,
    /// `current`, `stale`, `pending` or `unknown`.
    pub validity: String,
    pub summary: Option<squeal_json::JsString>,
}

/// The worktree's states the sections read (`WorktreeStates`, row 032-13).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StatesView {
    /// By `testFileId`.
    pub files: std::collections::HashMap<String, FileTally>,
    /// In `knownStates.list` order.
    pub notable: Vec<NotableState>,
}

/// One `runtimeFiles` rule of the policy (`RuntimeFileRule`, row 032-11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeFileRule {
    /// JavaScript strings, as the policy holds them: a lone surrogate is kept.
    pub project: squeal_json::JsString,
    pub tests: Vec<squeal_json::JsString>,
    pub paths: Vec<squeal_json::JsString>,
    pub created_by_run: bool,
}

/// The policy's keys `runtimeFilesStatus` reads (`loadPolicy(root).policy`, row 032-11).
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimePolicy {
    pub rules: Vec<RuntimeFileRule>,
    /// `policy.inputs` as JSON, in the policy's own property order.
    pub inputs: squeal_json::Value,
}

/// The policy's keys the `code` block reads (`readPolicy(root)`, row 032-11).
#[derive(Debug, Clone, PartialEq)]
pub struct CodePolicy {
    /// `complexity.enabled`.
    pub complexity_enabled: bool,
    /// `complexity.threshold`.
    pub threshold: squeal_json::Value,
    /// `coverage.enabled`; coverage is on with it and `complexity.enabled` (`coverageOn`).
    pub coverage_enabled: bool,
    /// `crap.enabled` and `coverage.untested`, which pick the coverage checks.
    pub crap_enabled: bool,
    pub coverage_untested: bool,
    /// `crap.threshold`.
    pub crap_threshold: squeal_json::Value,
    /// `vitest.exclude` then `vitest.excludeProjects`: the test files Squeal does not read, as
    /// JavaScript strings (a lone surrogate is kept).
    pub not_read: Vec<squeal_json::JsString>,
    /// Whether `squeal.config.json` itself sets `crap.enabled` and `coverage.untested` to `true`
    /// (`setWithoutCoverage` reads the file, not the policy).
    pub file_sets_crap: bool,
    pub file_sets_untested: bool,
}
