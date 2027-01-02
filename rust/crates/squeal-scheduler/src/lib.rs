//! One worktree's scheduler. All times are caller-supplied monotonic milliseconds.
//! Drive `Scheduler::step` until idle. Never release a lane on a cancel request.

mod asked;
pub mod capacity;
mod claims;
pub use claims::Peer;
mod groups;
mod kept;
pub use groups::{Group, Moment};
mod aside;
pub use aside::Aside;
mod beside;
mod broad;
mod early;
mod plan;
mod queue;
mod remote;
pub use remote::{RemoteUnbound, heals_on_recovery};
mod rest;
pub use rest::Resting;
mod repeated;
pub use repeated::{RestCause, Retry};
mod runs;
mod setup;
pub use runs::{Cancel, End, Report};
mod width;

use std::collections::{BTreeMap, BTreeSet};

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
    /// Catch-up caused by an edit. Starts the lane clock, unlike a pull.
    EditCatchUp,
    CatchUp,
    Backlog,
}

/// Routing observation for one class of runs. `None` means no remote grant observed yet.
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
    /// None for the fast queue. Group ids follow policy order.
    pub group: Option<u32>,
    pub priority: Priority,
    pub forced: bool,
    /// Forced to look again at a new failure, at this key only (032-904). The
    /// result it has stands meanwhile, so nothing waits for this run.
    pub second: bool,
    /// Its code or configuration changed: somebody edited it, whatever else
    /// moved the key. Its refused runs are counted from zero.
    pub edited: bool,
    /// The key without the names in the worktree itself, if it has them. When
    /// only those moved, nobody has edited anything (`note_names`).
    pub bare: Option<String>,
    /// Only files outside the worktree moved the key, which no run of it may
    /// have written. That is no edit of the test: its rest starts again.
    pub outside: bool,
    /// All that moved the key is what the open run of the file can have written
    /// itself (032-1318). It cuts nothing: the next run would write it again.
    pub by_run: bool,
    /// Or it is that, and that the run, which has ended, read more than the key
    /// had (032-1324). Nobody else moved anything.
    pub itself: bool,
    pub duration_ms: Option<u64>,
    /// Background route for backlog tiers and turns.
    pub placement: Placement,
    /// A named batch follows edit routing, independently of the background route.
    pub promoted_placement: Placement,
    /// Runner part. One tier holds files of one part, since one host runs it.
    pub part: u32,
    pub min_workers: usize,
    pub max_workers: usize,
    /// Some(n) for a non-cancelling runner with up to n light files per backlog slot.
    pub slot: Option<usize>,
    /// Set by the scheduler until its key changes: it came back from the
    /// remote machine, which can refuse it again, so it runs here.
    pub here: bool,
    /// Changed before the daemon started: a newer edit goes first.
    pub older: bool,
    /// An edit's work beside very many others: tests that import what changed,
    /// none of which has its name. They share runs (032-907).
    pub many: bool,
}

impl Work {
    /// Its background run goes to a remote machine.
    fn remote(&self) -> bool {
        matches!(self.placement, Placement::Remote(_))
    }
    pub fn new(id: FileId, key: String, revision: u64, lane: Lane) -> Self {
        Self {
            id,
            key,
            revision,
            lane,
            group: None,
            priority: Priority::NeverRun,
            forced: false,
            second: false,
            edited: false,
            bare: None,
            outside: false,
            by_run: false,
            itself: false,
            duration_ms: None,
            placement: Placement::Local,
            promoted_placement: Placement::Local,
            part: 0,
            min_workers: 1,
            max_workers: usize::MAX,
            slot: None,
            here: false,
            older: false,
            many: false,
        }
    }

    /// Do these two keys differ in names in the worktree itself at most?
    fn same_but_names(&self, other: &Self) -> bool {
        let bare = |w: &Self| w.bare.clone().unwrap_or_else(|| w.key.clone());
        (self.bare.is_some() || other.bare.is_some()) && bare(self) == bare(other)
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

/// What the execution-host pool sees of a tier (TS `poolKind`, `poolLaneOf`),
/// apart from the clone queue's Edit/Batch urgency. See `capacity/bridge/NOTES.md`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PoolAsk {
    /// Backlog sits under the background ceiling; checkpoint does not.
    pub kind: capacity::host::Kind,
    /// Slow for a low-priority group's tier, else fast.
    pub lane: capacity::host::Lane,
    /// An explicit group request: it runs without a grant instead of waiting.
    pub explicit: bool,
    /// The group whose own lane asks, for the wait's name in status.
    pub group: Option<u32>,
}

impl PoolAsk {
    /// Turn and backlog sit under the ceiling; batch and slow are checkpoint.
    pub const fn of(kind: Kind) -> Self {
        let kind = match kind {
            Kind::Turn | Kind::Backlog => capacity::host::Kind::Backlog,
            Kind::Edit | Kind::Batch | Kind::Slow => capacity::host::Kind::Checkpoint,
        };
        Self {
            kind,
            lane: capacity::host::Lane::Fast,
            explicit: false,
            group: None,
        }
    }
}

/// A pure offer, not an acquired lease. Reserve only the returned tier's allocation.
#[derive(Clone, Copy, Debug)]
pub struct Ask {
    pub lane: Lane,
    pub kind: Kind,
    pub want: usize,
    pub least: usize,
    pub pool: PoolAsk,
}

#[derive(Clone, Copy, Debug)]
pub struct Grant {
    pub workers: usize,
    /// The width a backlog budget scales against (C4 step 5): under the
    /// background ceiling for backlog, the permanent cap for checkpoint.
    /// None without a shared ceiling.
    pub full_width: Option<usize>,
    /// The most workers one tier can ever hold here; a larger minimum is
    /// permanent, not contention. None without a shared pool.
    pub most: Option<usize>,
    /// The minimum the hosted pool agreed for this ask, never zero: a
    /// runner floor above the registered permanent cap runs at the cap
    /// (026-33, decision 19219). None keeps `Ask::least`.
    pub least: Option<usize>,
    /// The execution host has not answered yet: neither a grant nor a
    /// refusal. Start nothing on this ask and look again.
    pub wait: bool,
}

impl Grant {
    pub fn local(workers: usize) -> Self {
        Self {
            workers,
            full_width: None,
            most: None,
            least: None,
            wait: false,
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
    /// The execution-host policy it was picked under, kept for a return.
    pub pool: PoolAsk,
    /// The background's kind of run, for files of an edit (`Work::many`).
    pub many: bool,
}

#[derive(Debug, PartialEq)]
pub enum Step {
    Start(Tier),
    Cancel(RunId, Cancel),
    /// Absolute next wake. None means wait for input only.
    Idle(Option<u64>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Queued,
    Running(RunId),
    Settled,
    Unknown,
}

impl Phase {
    /// It is queued or runs. `ended` have ended, and wait for their save.
    pub fn goes_on(self, ended: &[RunId]) -> bool {
        match self {
            Self::Queued => true,
            Self::Running(id) => !ended.contains(&id),
            _ => false,
        }
    }
}

struct Entry {
    work: Work,
    seq: u64,
    origin: Origin,
    phase: Phase,
    cap: usize,
    /// Runs refused in a row, whatever key each selected.
    refused: u32,
    /// Cause of the last timed rest at this key, if known.
    retry: Retry,
    /// Refused ones among them that an edit had cut. Those do not count.
    spared: u8,
    /// The run that `refused` counted last. An edit can still cut it.
    counted: Option<RunId>,
    /// Only names in the worktree itself moved during the last of them.
    by_names: bool,
    /// `Work::by_run`, of each move of the key since the open run began.
    by_run: bool,
    /// The same of `Work::itself`.
    itself: bool,
    /// Those names at the start of each.
    tried: Vec<std::sync::Arc<str>>,
    rest: Option<rest::Rest>,
    batch: Option<u64>,
    /// That wait is for many files, and they run in the slots (`broad.rs`).
    broad: bool,
    cut: bool,
    /// The last daemon left it waiting. It can be what hung there.
    left: bool,
    /// An edit has queued it, and not only a key that moved by itself.
    by_edit: bool,
    /// Somebody waits for this key, even when they joined a running file.
    /// Unlike `requested`, this changes no admission or cancellation rule.
    explicit: bool,
    requested: bool,
    /// Starts since it was asked for that left it queued, without a result.
    lost_starts: u8,
    commit_asked: bool,
    ready_at: u64,
    claim: claims::Claim,
}

struct Flight {
    tier: Tier,
    beside: bool,
    /// When it started or last ended a file.
    progress: u64,
    slot: bool,
    /// Its runner has answered. The result is not yet saved.
    answered: bool,
    seq: u64,
    cancelled: Option<Cancel>,
    /// It hung when it was cancelled.
    hung: bool,
    ended: BTreeSet<FileId>,
    selected: BTreeMap<FileId, Work>,
    /// The names in the worktree itself when it started.
    names: rest::Names,
    setups: Option<setup::Setups>,
    /// `Scheduler::changes` when it started.
    changes: u64,
}

#[derive(Default, Clone, Copy)]
struct Turns {
    recent_tiers: usize,
    batch_turn: bool,
    /// The last turn took nothing older, so the next one does.
    older: bool,
    /// How many files the last run of many had, none after another edit's tier.
    many: usize,
}

pub struct Scheduler {
    policy: Policy,
    seq: u64,
    files: BTreeMap<FileId, Entry>,
    peer_waits: BTreeSet<FileId>,
    flights: BTreeMap<RunId, Flight>,
    /// Those that have ended and wait for another listing (`aside.rs`).
    waiting: BTreeMap<RunId, Flight>,
    turns: Turns,
    /// The longest file of the runs since very many wait for an edit.
    shown: BTreeMap<Lane, u64>,
    before_start: Option<(RunId, Turns)>,
    waits: BTreeMap<FileId, (u64, u64)>,
    /// Files without an entry whose edit still has no result.
    unlisted: BTreeMap<FileId, Origin>,
    quiet: queue::Quiet,
    /// Background runs cut in a row without a result of any file (`early.rs`).
    fruitless: BTreeMap<Lane, u8>,
    groups: BTreeMap<u32, groups::GroupState>,
    /// See `hold_groups`.
    groups_held: bool,
    hold: Option<u64>,
    idle: Option<bool>,
    asks_idle: std::cell::Cell<bool>,
    dormant: bool,
    revision_at: Option<u64>,
    names: rest::Names,
    /// How often the files changed.
    changes: u64,
    /// The setups whose last start worked (`setup.rs`).
    works: BTreeSet<setup::Setup>,
    /// Something changed while a setup may have been on its way to fail.
    marked: bool,
    /// The last change came while a setup may have been on its way to fail.
    unsure: bool,
    /// The broken setups that had a start for such a change since the last edit.
    second: BTreeSet<setup::Setup>,
}

impl Scheduler {
    pub fn new(policy: Policy) -> Self {
        Self {
            policy,
            seq: 0,
            files: BTreeMap::new(),
            peer_waits: BTreeSet::new(),
            names: Default::default(),
            flights: BTreeMap::new(),
            waiting: BTreeMap::new(),
            turns: Turns::default(),
            shown: BTreeMap::new(),
            before_start: None,
            waits: BTreeMap::new(),
            unlisted: BTreeMap::new(),
            quiet: queue::Quiet::default(),
            fruitless: BTreeMap::new(),
            groups: BTreeMap::new(),
            groups_held: false,
            hold: None,
            idle: None,
            asks_idle: Default::default(),
            dormant: false,
            revision_at: None,
            changes: 0,
            works: BTreeSet::new(),
            marked: false,
            unsure: false,
            second: BTreeSet::new(),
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

    /// The phase to show. A file whose key moved without an edit while it ran is
    /// queued at the new one, or rests, yet that run goes on (032-1333). An edit cuts
    /// it, and where it does not, a named wait must find the file queued.
    /// That holds to the end of the run: what its file said comes only then.
    pub fn shown(&self, id: FileId, phase: Phase) -> Phase {
        let goes_on = || {
            let now = self.files.get(&id).filter(|e| e.by_run || !e.by_edit)?;
            // Somebody asked for another run at the same key. That one has not begun.
            let asked = |ran: &Work| now.work.forced && ran.key == now.work.key;
            let open = |f: &&Flight| {
                f.selected.get(&id).is_some_and(|ran| !asked(ran)) && f.cancelled.is_none()
            };
            self.flights.values().find(open).map(|f| f.tier.id)
        };
        match phase {
            Phase::Queued | Phase::Unknown => goes_on().map_or(phase, Phase::Running),
            _ => phase,
        }
    }

    /// What is queued or runs, as `shown`.
    pub fn shown_unfinished(&self) -> impl Iterator<Item = (&Work, Phase)> {
        self.files
            .values()
            .map(|e| (&e.work, self.shown(e.work.id, e.phase)))
            .filter(|(_, p)| matches!(p, Phase::Queued | Phase::Running(_)))
    }

    /// Queued and running work, with its phase.
    pub fn unfinished(&self) -> impl Iterator<Item = (&Work, Phase)> {
        let open = |p| matches!(p, Phase::Queued | Phase::Running(_));
        self.files
            .values()
            .filter(move |e| open(e.phase))
            .map(|e| (&e.work, e.phase))
    }

    fn pending(&self) -> impl Iterator<Item = &Entry> {
        self.files.values().filter(|e| e.phase == Phase::Queued)
    }

    /// What a fast tier may start by itself now. A group's files enter as
    /// edits too, but wait for their group: only `slow` starts them. The start
    /// rule and what cancels or cuts a run read the same list, or a run is
    /// cut for files that cannot follow it, again at each start (032-574).
    fn due(&self, now: u64) -> impl Iterator<Item = &Entry> {
        self.pending()
            .filter(move |e| e.work.group.is_none() && e.ready_at <= now)
    }

    pub fn running(&self) -> impl Iterator<Item = &Tier> {
        self.flights.values().map(|f| &f.tier)
    }

    /// Why the file waits or ran last. A named wait for it counts as an edit,
    /// and so does a file that nothing is known of.
    pub fn origin(&self, id: FileId) -> Origin {
        let waits = self.files.get(&id).filter(|e| !e.first());
        waits.map_or(Origin::Edit, |e| e.origin)
    }

    /// The run of this file that is queued or open is only a second look, or one
    /// that waits for a global setup to work.
    pub fn looks_again(&self, id: FileId) -> bool {
        self.files.get(&id).is_some_and(|e| {
            let open = matches!(e.phase, Phase::Queued | Phase::Running(_));
            e.work.second && (open || e.blocked())
        })
    }

    pub fn state(&self, id: FileId) -> Option<(&Work, Phase)> {
        self.files.get(&id).map(|e| match e.rest {
            // Its run is still open, and has not told yet why it rests.
            Some(_) if self.runs(id) => (&e.work, Phase::Queued),
            _ => (&e.work, e.phase),
        })
    }
}
