//! Lint surfaces (017 D8). A missing result never implies zero findings.
mod deliver;
mod format;
mod json;
mod named;
mod news;
mod report;
mod snapshot;
mod source;
mod told;
pub use deliver::*;
pub use format::*;
pub use named::*;
pub use news::*;
pub use report::*;
pub use snapshot::*;
pub use source::*;
pub use told::*;

use crate::{core::*, store::*};
use rusqlite::Result;
use squeal_json::{Object, Value, array, object, parse, to_string};
use std::collections::{HashMap, HashSet};

pub const LINT_LISTED_MAX: usize = 5;
pub const UNKNOWN_FILES_LISTED: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintNewsEntry {
    pub check: LintCheckId,
    pub change: LintChange,
    pub findings: Option<usize>,
    pub revision: i64,
    pub stale: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SummaryReason {
    First,
    Config,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintSummary {
    pub reason: SummaryReason,
    pub revision: i64,
    pub failing: usize,
    pub stale: usize,
}
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct LintNews {
    pub entries: Vec<LintNewsEntry>,
    pub more: usize,
    pub summary: Option<LintSummary>,
    pub failed: Option<String>,
    pub off: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LintWaitCause {
    Ceiling,
    Share,
    Queue,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LintCpuWait {
    pub since: i64,
    pub busy: Option<f64>,
    pub limit: f64,
    pub cause: LintWaitCause,
}
#[derive(Default, Clone, Debug, PartialEq)]
pub struct LintProgress {
    pub done: usize,
    pub total: usize,
    pub cpu_wait: Option<LintCpuWait>,
}
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct LintReasons {
    pub off: Option<String>,
    pub tools_off: Vec<String>,
    pub failed: Option<String>,
    pub unreadable: Option<String>,
}
#[derive(Default, Clone, Debug, PartialEq)]
pub struct LintRegistration {
    pub failing: usize,
    pub stale: usize,
    pub linting: Option<LintProgress>,
    pub reasons: LintReasons,
}
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct LintCounts {
    pub files: usize,
    pub failing: usize,
    pub stale: usize,
    pub pending: usize,
    pub unknown: usize,
    pub reasons: Vec<(String, usize)>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Since {
    Session,
    Oldest,
}
#[derive(Default, Clone, Debug, PartialEq)]
pub struct LintStatus {
    pub counts: LintCounts,
    pub since_registration: usize,
    pub since: Option<Since>,
    pub awaiting_pause: usize,
    pub awaiting_run: Vec<(String, usize)>,
    pub linting: Option<LintProgress>,
    pub reasons: LintReasons,
}
/// Revision lower bound with (exclusive, inclusive] gaps when this consumer was absent.
#[derive(Default, Debug)]
pub struct CodeBound {
    pub since: i64,
    pub gaps: Vec<(i64, i64)>,
}
impl CodeBound {
    pub fn owns(&self, revision: i64) -> bool {
        revision > self.since
            && !self
                .gaps
                .iter()
                .any(|&(a, b)| revision > a && revision <= b)
    }
}
