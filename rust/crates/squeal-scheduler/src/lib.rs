//! One worktree's scheduler. All times are caller-supplied monotonic milliseconds.
//! Drive `Scheduler::step` until idle. Never release a lane on a cancel request.

mod plan;
mod width;

use std::collections::BTreeMap;

/// The engine interns both halves of a TestFileRef. Paths alone are not unique.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct FileId {
    pub project: u32,
    pub path: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Lane(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct RunId(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Priority {
    Failing,
    Edited,
    Direct,
    Transitive,
    NeverRun,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Origin {
    Edit,
    CatchUp,
    Backlog,
}

/// Routing observation for background runs. `None` means no remote grant observed yet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Placement {
    Local,
    Remote(Option<usize>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Work {
    pub id: FileId,
    pub key: String,
    pub revision: u64,
    pub lane: Lane,
    pub priority: Priority,
    pub forced: bool,
    pub duration_ms: Option<u64>,
    pub placement: Placement,
    /// Runner part (parts in the same lane execute serially).
    pub part: u32,
    pub min_workers: usize,
    pub max_workers: usize,
    /// Some(n) for a non-cancelling runner with up to n light files per backlog slot.
    pub slot: Option<usize>,
}

impl Work {
    pub fn new(id: FileId, key: String, revision: u64, lane: Lane) -> Self {
        Self {
            id,
            key,
            revision,
            lane,
            priority: Priority::NeverRun,
            forced: false,
            duration_ms: None,
            placement: Placement::Local,
            part: 0,
            min_workers: 1,
            max_workers: usize::MAX,
            slot: None,
        }
    }

    fn width(&self, grant: usize) -> usize {
        grant.min(self.max_workers).max(self.min_workers).max(1)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Policy {
    tier_size: usize,
    backlog_size: usize,
    timeout_ms: Option<u64>,
}

impl Policy {
    pub fn new(tier_size: usize, backlog_size: usize, timeout_ms: Option<u64>) -> Self {
        assert!(tier_size > 0 && backlog_size > 0);
        Self {
            tier_size,
            backlog_size,
            timeout_ms,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Edit,
    Turn,
    Backlog,
    Batch,
    Slow,
}

/// A pure offer, not an acquired lease. Reserve only the returned tier's allocation.
#[derive(Clone, Copy, Debug)]
pub struct Ask {
    pub lane: Lane,
    pub kind: Kind,
    pub want: usize,
    pub least: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Grant {
    pub workers: usize,
    /// Pool ceiling, or None without a shared ceiling.
    pub full_width: Option<usize>,
}

impl Grant {
    pub fn local(workers: usize) -> Self {
        Self {
            workers,
            full_width: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Allocation {
    Unleased,
    Local(usize),
    Remote(Option<usize>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tier {
    pub id: RunId,
    pub lane: Lane,
    pub kind: Kind,
    pub files: Vec<FileId>,
    pub allocation: Allocation,
    pub started_at: u64,
    pub estimated_end: f64,
    pub deadline: Option<u64>,
}

#[derive(Debug, PartialEq)]
pub enum Step {
    Start(Tier),
    Idle(Option<u64>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Queued,
    Running(RunId),
    Settled,
    Unknown,
}

struct Entry {
    work: Work,
    seq: u64,
    origin: Origin,
    phase: Phase,
    cap: usize,
}

struct Flight {
    tier: Tier,
    slot: bool,
}

pub struct Scheduler {
    policy: Policy,
    seq: u64,
    files: BTreeMap<FileId, Entry>,
    flights: BTreeMap<RunId, Flight>,
    recent_tiers: usize,
}

impl Scheduler {
    pub fn new(policy: Policy) -> Self {
        Self {
            policy,
            seq: 0,
            files: BTreeMap::new(),
            flights: BTreeMap::new(),
            recent_tiers: 0,
        }
    }

    fn sequence(&mut self) -> u64 {
        self.seq = self
            .seq
            .checked_add(1)
            .expect("worktree exhausted scheduler ids");
        self.seq
    }

    pub fn queued(&self) -> impl Iterator<Item = &Work> {
        self.pending().map(|e| &e.work)
    }

    fn pending(&self) -> impl Iterator<Item = &Entry> {
        self.files.values().filter(|e| e.phase == Phase::Queued)
    }

    pub fn running(&self) -> impl Iterator<Item = &Tier> {
        self.flights.values().map(|f| &f.tier)
    }

    pub fn state(&self, id: FileId) -> Option<(&Work, Phase)> {
        self.files.get(&id).map(|e| (&e.work, e.phase))
    }

    pub fn enqueue(&mut self, _now: u64, mut work: Work, mut origin: Origin) {
        let mut seq = self.sequence();
        if let Some(old) = self.files.get(&work.id) {
            if old.work.revision > work.revision {
                return;
            }
            if old.phase == Phase::Queued {
                seq = old.seq;
                origin = origin.min(old.origin);
                work.priority = work.priority.min(old.work.priority);
                work.forced |= old.work.forced;
            } else if old.work.key == work.key && !work.forced && old.phase != Phase::Unknown {
                return;
            }
        }
        self.files.insert(
            work.id,
            Entry {
                work,
                seq,
                origin,
                phase: Phase::Queued,
                cap: usize::MAX,
            },
        );
    }
}
