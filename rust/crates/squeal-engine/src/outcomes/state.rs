//! One current set per file, plus the delta to write on its replacement.
use super::{Selection, TempRoots};
use crate::paths::PathId;
use squeal_json::JsString;
use squeal_keys::failure::{FailureText, SourceLocation};
use squeal_store::repos::TestFileRef;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    pub worktree: String,
    pub run_id: String,
    /// Revision and commit selected, not the revision of the transition.
    pub revision: i64,
    pub commit: Option<String>,
    pub dirty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Check {
    Test(JsString),
    File,
    /// A worktree check, never in a file's keyed state set.
    Setup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail,
    Skip,
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub check: Check,
    pub outcome: Outcome,
    pub duration_ms: Option<f64>,
    pub location: Option<SourceLocation>,
    pub summary: Option<JsString>,
    pub fingerprint: Option<JsString>,
}

// Within one project and test path, D5 distinguishes (kind, full_name).
// Compare the writer's TEXT spelling without changing the JS evidence.
pub(super) fn distinct_checks(states: &[State]) -> bool {
    let mut seen = HashSet::new();
    states.iter().all(|s| {
        seen.insert(match &s.check {
            Check::Setup => return false,
            Check::File => None,
            Check::Test(name) => Some(name.to_string_lossy()),
        })
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    /// None for unknown. Only a matching, independently current key proves validity.
    pub key: Option<String>,
    pub run: Provenance,
    pub recorded_at: i64,
    /// Without a key, as in `FileOutcome`.
    pub seen_at: Option<String>,
    pub remote: Option<String>,
    pub states: Vec<State>,
}

impl Known {
    /// A failure that no key proves (032-1318), and `now`, the key of the file,
    /// is the one after that run: nothing has changed since.
    pub fn stands(&self, now: &str) -> bool {
        self.key.is_none()
            && self.seen_at.as_deref() == Some(now)
            && self.states.iter().any(|s| s.outcome == Outcome::Fail)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    FirstSeenFail,
    PassToFail,
    FailChanged,
    FailToPass,
    ToUnknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    pub check: Check,
    pub kind: Kind,
    pub from: Option<Outcome>,
    pub to: Outcome,
    pub from_fingerprint: Option<JsString>,
    pub to_fingerprint: Option<JsString>,
}

/// When a file that rests runs again.
#[derive(Debug, Clone)]
pub enum Next {
    Env,
    /// Epoch milliseconds.
    At(i64),
    /// When somebody runs its group, or, if so said, at a commit.
    Group {
        name: String,
        commit: bool,
    },
    /// When something other than names in the worktree itself moves, when
    /// others stand there, or when somebody asks.
    Names,
}

/// A file whose next run waits if this one is refused.
#[derive(Debug, Clone)]
pub struct Rest {
    pub previous: squeal_scheduler::Retry,
    /// Refused runs in a row, with this one.
    pub runs: u32,
    pub next: Next,
    /// The directories of its key as they are now.
    pub listings: Vec<(Option<PathId>, String)>,
    /// Only names in the worktree itself moved during this run.
    pub names: bool,
    /// Only the run itself moved its key: what it can have written, or what it read
    /// for the first time (032-1324).
    pub itself: bool,
    /// Files that changed in the linked folders that it uses.
    pub outside: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Completed,
    Crashed,
    Cancelled,
    TimedOut,
    Lost,
    NotStarted,
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Includes failures and skips. Never a claim that the tests passed.
    Accepted,
    /// As good a run as an accepted one, of a file that keeps no result: its
    /// states were seen, and are current at no key (032-875).
    Seen,
    /// Distinct JS test names share one frozen SQLite check identity.
    NameCollision,
    Stale,
    Unstable,
    Missing,
    Invalid,
    UnprovedRemote,
    Focused,
    Cancelled,
    TimedOut,
    Lost,
    NotStarted,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct ResultBatch {
    pub seq: u64,
    pub run: Provenance,
    /// The ledger's epoch as the run began.
    pub began: u64,
    /// Revision and time at completion, for the transition log.
    pub revision: i64,
    pub at: i64,
    pub end: End,
    pub failure: Option<JsString>,
    pub files: Vec<FileOutcome>,
    pub setups: super::Setups,
}

#[derive(Debug, Clone)]
pub struct Failure {
    pub text: Arc<FailureText>,
    /// Original result location, before applying the first error's frame.
    pub location: Option<SourceLocation>,
}

#[derive(Debug, Clone)]
pub struct FileOutcome {
    pub file: TestFileRef,
    pub(super) path: PathId,
    /// At most three samples from the failed runtime proof.
    pub(crate) unmade: Vec<String>,
    /// The selected key, or for Accepted the one it grew to by this run.
    /// Write results under it ONLY for Accepted.
    pub key: String,
    pub decision: Decision,
    /// Only for Seen: the key of the file when its run ended, with what the run
    /// itself wrote. While the file has it, nothing has changed since (032-1333).
    pub seen_at: Option<String>,
    /// It ran here, and only a run on the machine can give it a result (032-1263).
    pub there_only: bool,
    pub(crate) cause: Option<squeal_scheduler::RestCause>,
    /// A proved result for a different machine. Never publish it as current.
    pub other: Option<(String, Vec<State>)>,
    /// A remote Vitest proof omitted a guest-only, ignored computed import.
    pub ignored_computed: bool,
    pub remote: Option<String>,
    pub states: Vec<State>,
    /// Ordered error JSON and its id. Never retained by Known.
    pub failures: HashMap<Check, Failure>,
    pub retired: Vec<Check>,
    pub transitions: Vec<Transition>,
}

impl FileOutcome {
    /// `results` keeps the reporter location, `known_states` uses `state.location`.
    pub fn result_location<'a>(&'a self, state: &'a State) -> Option<&'a SourceLocation> {
        match self.failures.get(&state.check) {
            Some(failure) => failure.location.as_ref(),
            None => state.location.as_ref(),
        }
    }

    pub(super) fn new(s: &Selection, path: PathId) -> Self {
        Self {
            file: s.file.clone(),
            path,
            unmade: vec![],
            key: s.key.clone(),
            decision: Decision::Stale,
            seen_at: None,
            there_only: false,
            cause: None,
            other: None,
            ignored_computed: false,
            remote: None,
            states: vec![],
            failures: HashMap::new(),
            retired: vec![],
            transitions: vec![],
        }
    }

    /// A refusal after which the file rests. Without a state nothing would say
    /// that it has no result, and why it does not run now.
    pub(super) fn rest(&mut self, previous: &[State], reason: String, roots: &TempRoots) {
        let summary = JsString::from(reason);
        self.unknown(previous, &summary);
        if !self.states.iter().any(|s| s.check == Check::File) {
            self.states.push(State {
                check: Check::File,
                outcome: Outcome::Unknown,
                duration_ms: None,
                location: None,
                summary: Some(summary),
                fingerprint: None,
            });
        }
        self.transitions = transitions(previous, &self.states, roots);
    }

    fn unknown(&mut self, previous: &[State], summary: &JsString) {
        self.states = previous
            .iter()
            .map(|s| State {
                check: s.check.clone(),
                outcome: Outcome::Unknown,
                duration_ms: None,
                location: s.location.clone(),
                summary: Some(summary.clone()),
                fingerprint: None,
            })
            .collect();
    }

    pub(super) fn compare(
        &mut self,
        previous: &[State],
        failure: Option<&JsString>,
        roots: &TempRoots,
    ) {
        match self.decision {
            Decision::Accepted | Decision::Seen => {
                let kept: HashSet<_> = self.states.iter().map(|s| &s.check).collect();
                self.retired.extend(
                    previous
                        .iter()
                        .filter(|s| !kept.contains(&s.check))
                        .map(|s| s.check.clone()),
                );
            }
            Decision::Cancelled
            | Decision::Stale
            | Decision::Unstable
            | Decision::NotStarted
            | Decision::Focused => return,
            reason => {
                let summary = failure
                    .map(|s| squeal_keys::failure::cap(s, squeal_keys::failure::SUMMARY_MAX_CHARS))
                    .unwrap_or_else(|| {
                        format!("squeal: {reason:?} result for {}", self.file.path).into()
                    });
                self.unknown(previous, &summary);
                // Revoke even a previous hit at the same key. No transition
                // can be attributed to an ambiguous report.
                if reason == Decision::NameCollision {
                    return;
                }
            }
        }
        self.transitions = transitions(previous, &self.states, roots);
    }
}

/// What the change from one set of a file to the next one says.
pub fn transitions(previous: &[State], next: &[State], roots: &TempRoots) -> Vec<Transition> {
    let before: HashMap<_, _> = previous.iter().map(|s| (&s.check, s)).collect();
    next.iter()
        .filter_map(|s| transition(before.get(&s.check).copied(), s, roots))
        .collect()
}

fn transition(before: Option<&State>, next: &State, roots: &TempRoots) -> Option<Transition> {
    use Outcome::*;
    let from = before.map(|s| s.outcome);
    let fingerprint = before.and_then(|s| s.fingerprint.as_ref());
    let kind = match (from, next.outcome) {
        (Some(Pass), Fail) => Kind::PassToFail,
        (Some(Fail), Fail)
            if fingerprint == next.fingerprint.as_ref()
                || fingerprint
                    .zip(next.fingerprint.as_ref())
                    .is_some_and(|(a, b)| {
                        roots.renormalize_fingerprint(a) == roots.renormalize_fingerprint(b)
                    }) =>
        {
            return None;
        }
        (Some(Fail), Fail) => Kind::FailChanged,
        (_, Fail) => Kind::FirstSeenFail,
        (Some(Fail), Pass) => Kind::FailToPass,
        (Some(Pass | Fail), Unknown) => Kind::ToUnknown,
        _ => return None,
    };
    Some(Transition {
        kind,
        check: next.check.clone(),
        from,
        to: next.outcome,
        from_fingerprint: fingerprint.cloned(),
        to_fingerprint: next.fingerprint.clone(),
    })
}
