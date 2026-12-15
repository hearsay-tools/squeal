//! Domain values shared by providers, the pass, storage and delivery.
use squeal_json::JsString;

macro_rules! names {
    ($name:ident { $($variant:ident => $text:literal),+ }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub fn as_str(self) -> &'static str { match self { $(Self::$variant => $text),+ } }
            pub fn parse(text: &str) -> Option<Self> { match text { $($text => Some(Self::$variant),)+ _ => None } }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f:&mut std::fmt::Formatter<'_>) -> std::fmt::Result {f.write_str(self.as_str())}
        }
    };
}
names!(LintTool { Eslint => "eslint", Oxlint => "oxlint" });
names!(LintSeverity { Warning => "warning", Error => "error" });
names!(LintCause { Edit => "edit", Config => "config" });
names!(LintChangeKind { FirstSeenFail => "first-seen-fail", PassToFail => "pass-to-fail", FailChanged => "fail-changed", FailToPass => "fail-to-pass", Removed => "removed" });
names!(LintOutcome { Pass => "pass", Fail => "fail", Pending => "pending", Unknown => "unknown" });
names!(JudgedOutcome { Pass => "pass", Fail => "fail" });
names!(LintTold { Count => "count", Full => "full" });
impl From<JudgedOutcome> for LintOutcome {
    fn from(outcome: JudgedOutcome) -> Self {
        match outcome {
            JudgedOutcome::Pass => Self::Pass,
            JudgedOutcome::Fail => Self::Fail,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintFinding {
    pub rule: Option<JsString>,
    pub message: JsString,
    pub severity: LintSeverity,
    pub line: u32,
    pub column: u32,
    pub line_hash: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingDelta {
    pub added: Vec<LintFinding>,
    pub removed: Vec<LintFinding>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintChange {
    pub kind: LintChangeKind,
    pub added: Vec<LintFinding>,
    pub removed: Vec<LintFinding>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LintCheckId {
    pub path: String,
    pub tool: LintTool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintResult {
    pub check: LintCheckId,
    pub key: String,
    pub outcome: JudgedOutcome,
    pub findings: Vec<LintFinding>,
    pub fingerprint: Option<String>,
    pub tool_version: String,
    pub linted_at: i64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintJudged {
    pub key: String,
    pub outcome: JudgedOutcome,
    pub fingerprint: Option<String>,
    pub blob: String,
    pub revision: i64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintKnownState {
    pub worktree_id: String,
    pub check: LintCheckId,
    pub outcome: LintOutcome,
    pub judged: Option<LintJudged>,
    pub stale: bool,
    pub reason: Option<String>,
    pub changed_at: i64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintTransition {
    pub worktree_id: String,
    pub check: LintCheckId,
    pub change: LintChange,
    pub revision: i64,
    pub at: i64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintViewEntry {
    pub check: LintCheckId,
    pub outcome: LintOutcome,
    pub fingerprint: Option<String>,
    pub told: LintTold,
    pub told_at: i64,
}
