//! Per-consumer test news. The caller owns registration, coherent reads and receipt fencing.
mod attribution;
pub use attribution::*;
mod delta;
mod failures;
mod lists;
mod provenance;
mod render;
pub use render::{Context, MESSAGE_CAP, Unread, render, render_complete};
pub(crate) use render::{Rendered, assemble};

pub use delta::{plan, same_fingerprint, transition};
use squeal_json::JsString;
pub use squeal_keys::volatile::TempRoots;
pub use squeal_text::{check::CheckId, detail::checks::Validity};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Pass,
    Fail,
    Skip,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    PassToFail,
    FirstSeenFail,
    FailChanged,
    ToUnknown,
    FailToPass,
    FailRetired,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Observation {
    pub outcome: Outcome,
    pub fingerprint: Option<JsString>,
}

impl Observation {
    pub fn new(outcome: Outcome) -> Self {
        Self {
            outcome,
            fingerprint: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub check: CheckId,
    pub seen: Observation,
    pub told_at: i64,
}

#[derive(Clone)]
pub struct History {
    pub from: Option<Outcome>,
    pub to: Observation,
    pub kind: Kind,
    pub at: i64,
}

#[derive(Clone)]
pub struct State {
    pub check: CheckId,
    pub seen: Observation,
    pub validity: Validity,
    pub observed_at: Option<i64>,
    pub summary: Option<JsString>,
    pub evidence: Evidence,
    /// Per-check audit trail, oldest first. Not a delivery cursor. Of a told
    /// check only what is newer than `View::told_at`.
    pub history: Vec<History>,
    /// Fingerprint at this check in the active baseline set. Null is stored as empty text.
    pub baseline: Option<JsString>,
    /// Birth sequence if this store has trustworthy marks.
    pub born: Option<i64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Mark {
    pub mark: i64,
    pub at: i64,
}

/// One pinned read. A missing consumer means no call to plan, not an empty view.
pub struct Snapshot<'a> {
    pub roots: &'a TempRoots,
    /// Reconciled, non-quiet engine proof for the complete pinned snapshot.
    pub fresh: bool,
    pub changes: Option<&'a Changes>,
    pub revision: i64,
    pub at: i64,
    pub view: &'a [View],
    pub states: &'a [State],
    pub mark: Option<Mark>,
    /// None without trusted triggers. Must cover the complete snapshot.
    pub high_mark: Option<i64>,
    /// `states` leaves out first passes. They are no entry, and the mark that a
    /// complete plan sets tells them.
    pub passes: bool,
}

pub struct Entry<'a> {
    pub check: &'a CheckId,
    pub kind: Kind,
    pub from: Option<Outcome>,
    pub observed_at: i64,
    pub baseline: bool,
    pub state: Option<&'a State>,
    pub retired_fingerprint: Option<&'a JsString>,
    pub validity: Option<Validity>,
    pub facts: Facts<'a>,
}

/// These are the only view effects. A positive receipt applies this exact owned value.
#[derive(Default, Debug, PartialEq)]
pub struct Patch {
    pub writes: Vec<View>,
    pub removals: Vec<CheckId>,
    pub advance: Option<Mark>,
}

pub struct Plan<'a> {
    pub revision: i64,
    pub entries: Vec<Entry<'a>>,
    pub patch: Patch,
    pub still_failing: Vec<&'a CheckId>,
}

impl Plan<'_> {
    /// `withDependencies`: feed the header only for a reported Node failure. `installed`
    /// is the snapshot's installed-lockfile evidence, None while no files are hashed.
    pub fn dependencies_installed(&self, installed: Option<bool>) -> Option<bool> {
        installed.filter(|_| {
            self.entries.iter().any(|entry| {
                entry.state.is_some_and(|s| {
                    s.seen.outcome == Outcome::Fail
                        && matches!(s.evidence.runner.as_deref(), Some("vitest" | "node-test"))
                })
            })
        })
    }
}
