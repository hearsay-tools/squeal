use super::*;
use crate::surface::LintWaitCause;
use std::path::PathBuf;

/// Fixed worktree identity. Use the major of the Node executable supplied to the provider.
pub struct LintPassOptions {
    pub root: PathBuf,
    pub worktree_id: String,
    pub tool: LintTool,
    pub format: ObjectFormat,
    pub node_major: i64,
}
impl LintPassOptions {
    pub fn new(
        root: impl Into<PathBuf>,
        worktree_id: impl Into<String>,
        tool: LintTool,
        format: ObjectFormat,
        node_major: i64,
    ) -> Self {
        Self {
            root: root.into(),
            worktree_id: worktree_id.into(),
            tool,
            format,
            node_major,
        }
    }
    pub(super) fn scope(&self) -> String {
        lint_scope(&self.worktree_id, self.tool)
    }
}

/// Inputs from the revision source and scheduler. `changes` must cover all revisions
/// since the last successful keying, including deleted paths. `files` are (path, git blob).
#[derive(Default, Debug)]
pub struct LintRevision {
    pub revision: i64,
    pub files: Vec<(String, String)>,
    pub changes: Vec<(i64, String)>,
    pub ignored: Vec<String>,
    pub installed: String,
    pub now: i64,
    pub pause_in: i64,
    pub idle_in: i64,
    pub refused: Option<LintGate>,
}
impl LintRevision {
    pub(super) fn after(&self, since: i64) -> impl Iterator<Item = &str> {
        self.changes
            .iter()
            .filter(move |(rev, _)| *rev > since && *rev <= self.revision)
            .map(|(_, p)| p.as_str())
    }
}
/// Edits include the program feed. Idle re-lints use backlog admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LintPart {
    Edit,
    Backlog,
}

#[derive(Clone, Copy, Debug)]
pub struct LintGate {
    /// No answer yet (032-381): not a refusal. The part loop ends with its
    /// usual wake, records nothing and keeps a prior refusal as it is.
    pub pending: bool,
    pub busy: Option<f64>,
    pub limit: f64,
    pub cause: LintWaitCause,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LintMoment {
    Edit,
    Pause,
    Stop,
    Commit,
    Manual,
}
impl LintMoment {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Pause => "pause",
            Self::Stop => "stop",
            Self::Commit => "commit",
            Self::Manual => "manual",
        }
    }
}
/// Groups are in policy order. The first matching group owns the tool.
#[derive(Clone, Debug)]
pub struct LintGroup {
    pub name: String,
    pub tools: Vec<LintTool>,
    pub at: LintMoment,
}
#[derive(Clone, Debug)]
pub struct LintPolicy {
    pub enabled: bool,
    pub tools: Vec<LintTool>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub groups: Vec<LintGroup>,
}
impl Default for LintPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            tools: vec![LintTool::Eslint, LintTool::Oxlint],
            include: vec!["**".into()],
            exclude: vec![],
            groups: vec![],
        }
    }
}
impl LintPolicy {
    pub fn group_of(&self, tool: LintTool) -> Option<&LintGroup> {
        self.groups.iter().find(|g| g.tools.contains(&tool))
    }
    pub fn group_tools(&self, name: &str) -> Vec<LintTool> {
        self.tools
            .iter()
            .copied()
            .filter(|&t| {
                self.group_of(t).map_or(
                    name == "lint" && !self.groups.iter().any(|g| g.name == name),
                    |g| g.name == name,
                )
            })
            .collect()
    }
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassMode {
    First,
    Config,
    #[default]
    Edit,
}
/// Counts include immediate follow-ups when the provider grew its inputs.
#[derive(Default, Debug)]
pub struct LintPassReport {
    pub revision: i64,
    pub mode: PassMode,
    pub keyed: usize,
    pub hits: usize,
    pub linted: usize,
    pub stale: usize,
    pub transitions: usize,
    pub grew: bool,
    /// A nudge arrived between parts. Run again with a fresh listing.
    pub interrupted: bool,
    /// The tool was not ready, or a config was written while it ran, so not all
    /// was done for what changed. The next pass needs the same changes again.
    pub untaken: bool,
    pub wake_at: Option<i64>,
    pub off: Option<String>,
    pub failed: Option<String>,
}
