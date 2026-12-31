use super::{Pending, View, pending};
use crate::MAX_WAIT_MS;
use squeal_json::JsString;
use std::collections::BTreeMap;

/// One row per testFileId (project NUL path), including pending states without keys.
pub type Files<'a> = BTreeMap<&'a JsString, File<'a>>;

#[derive(Default, Clone, Copy)]
pub struct File<'a> {
    /// No inventory row, explicit null, or a key. Never equate missing with null on a poll.
    pub key: Option<Option<&'a JsString>>,
    pub pending_check: bool,
    pub queued: bool, // queued or running
    pub undelivered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    Legacy,
    Key(Option<JsString>),
}

impl Saved {
    fn matches(&self, file: Option<&File<'_>>) -> bool {
        match self {
            Self::Legacy => true,
            Self::Key(saved) => file.and_then(|f| f.key) == Some(saved.as_ref()),
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct Idle {
    pub owed: BTreeMap<JsString, Saved>,
    pub revision: Option<u64>,
    pub new_test_files: bool,
    pub handoff_ms: Option<u64>,
}

/// A new end retains the existing hold count. Use the live rows inside the guarded end.
pub fn end_turn(
    files: &Files<'_>,
    revision: u64,
    refining: bool,
    pending_only: bool,
    handoff_ms: Option<u64>,
) -> Idle {
    let mut owed = BTreeMap::new();
    for (&id, f) in files {
        let key = f.key.flatten();
        if f.pending_check || (key.is_some() && f.queued) || (!pending_only && f.undelivered) {
            owed.insert(id.clone(), Saved::Key(key.cloned()));
        }
    }
    Idle {
        owed,
        revision: Some(revision),
        new_test_files: refining,
        handoff_ms,
    }
}

pub struct Delta<'a> {
    pub file: &'a JsString,
    /// No prior outcome, after resolving registration birth marks.
    pub first: bool,
    pub retired: bool,
    pub observed_at: u64,
}

impl Idle {
    pub fn waited_for(&self, entry: &Delta<'_>, files: &Files<'_>) -> bool {
        if let Some(key) = self.owed.get(entry.file) {
            return key.matches(files.get(entry.file));
        }
        self.new_test_files
            && entry.first
            && !entry.retired
            && self
                .revision
                .is_none_or(|revision| entry.observed_at <= revision)
    }

    fn trimmed(&self, files: &Files<'_>) -> Option<Self> {
        let keep = |id: &JsString, saved: &Saved| {
            let file = files.get(id);
            file.is_some_and(|f| f.pending_check || f.queued) && saved.matches(file)
        };
        if self.owed.iter().all(|(id, key)| keep(id, key)) {
            return None;
        }
        let mut next = self.clone();
        next.owed.retain(|id, key| keep(id, key));
        Some(next)
    }
}

/// Only a user prompt resets counted holds. A wake or resume retakes the same budget.
#[derive(Clone, Copy)]
pub enum Take {
    Prompt,
    Resume,
    Hold,
}

impl Take {
    pub fn holds(self, prior: u64) -> u64 {
        match self {
            Self::Prompt => 0,
            Self::Resume => prior,
            Self::Hold => prior.saturating_add(1),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum IdleAction {
    Pending {
        wait: Pending,
        trim: Option<Idle>,
    },
    /// Eligible delta indices in original order. Prepare only these, not the whole view.
    Wake(Vec<usize>),
    TouchSeen,
    Silent,
}

/// Start only after winning waiter ownership. Loss of ownership or cancellation drops this
/// state. Never retain a SQLite change marker across polls on different snapshots.
#[derive(Clone)]
pub struct IdleWait {
    deadline: u64,
    grace: u64,
    turn: Option<u64>,
    done: bool,
}

impl IdleWait {
    pub fn new(started: u64, timeout_ms: u32, turn: Option<u64>) -> Self {
        Self {
            deadline: started.saturating_add(u64::from(timeout_ms.min(MAX_WAIT_MS))),
            grace: started.saturating_add(10_000),
            turn,
            done: false,
        }
    }

    /// None is proven absence of registration, not a read error. The caller must fence
    /// the first registration's generation from then on, including at the receipt.
    pub fn poll(
        &mut self,
        now: u64,
        view: Option<&View<'_>>,
        idle: &Idle,
        files: &Files<'_>,
        entries: &[Delta<'_>],
    ) -> IdleAction {
        if self.done {
            return IdleAction::Silent;
        }
        self.done = true;
        let Some(view) = view else {
            let by = self.grace.min(self.deadline);
            if self.turn.is_some() || now >= by {
                return IdleAction::Silent;
            }
            self.done = false;
            return IdleAction::Pending {
                wait: pending(now, by, 100),
                trim: None,
            };
        };
        if self.turn.is_none() && now > self.grace {
            return IdleAction::Silent;
        }
        if *self.turn.get_or_insert(view.turn) != view.turn {
            return IdleAction::Silent;
        }
        if now >= self.deadline {
            return IdleAction::TouchSeen;
        }
        let mut trim = None;
        if view.idle && (!idle.owed.is_empty() || idle.new_test_files) {
            let eligible: Vec<_> = entries
                .iter()
                .enumerate()
                .filter_map(|(i, e)| idle.waited_for(e, files).then_some(i))
                .collect();
            if !eligible.is_empty() || view.runner_untold {
                return IdleAction::Wake(eligible);
            }
            trim = idle.trimmed(files);
        }
        self.done = false;
        IdleAction::Pending {
            wait: pending(now, self.deadline, 250),
            trim,
        }
    }
}
