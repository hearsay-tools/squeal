//! 032-560. What changed since the daemon ran last is found by the pass that
//! starts the engine. It runs too, but after an edit that is made now.
use super::*;

/// From so many paths of keys on, what a start or one revision changed is
/// catch-up and no edit (TS `CATCH_UP_KEYED_PATHS`, 011-22).
const CATCH_UP_PATHS: usize = 10;

/// A revision that the last daemon recorded and whose tests have not all run
/// (032-783). The files are as it saw them, so no pass finds a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unanswered {
    pub revision: i64,
    /// A reason to run every file that reads its paths, and not only one that
    /// was left waiting.
    pub all: bool,
    pub paths: Vec<Vec<u8>>,
}

/// Paths that the pass of the start changed, and no pass after it.
#[derive(Default)]
pub(super) struct Earlier {
    paths: HashSet<PathId>,
    /// Those that the last daemon recorded: the last revision, and its `all`.
    recorded: HashMap<PathId, (i64, bool)>,
}

impl Earlier {
    /// `first`: nothing was observed before this pass.
    pub fn note(&mut self, first: bool, changes: impl Iterator<Item = PathId>) {
        for path in changes {
            self.recorded.remove(&path);
            if first {
                self.paths.insert(path);
            } else {
                self.paths.remove(&path);
            }
        }
    }
    pub fn contains(&self, path: &PathId) -> bool {
        self.paths.contains(path)
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    /// Whether this change is a reason to run a file whose last run here was at
    /// the revision `ran`.
    pub fn is_reason(&self, path: &PathId, owed: bool, ran: Option<i64>) -> bool {
        (self.recorded.get(path))
            .is_none_or(|&(at, all)| (all || owed) && ran.is_none_or(|ran| ran < at))
    }
}

/// Counts what a key names, so not a document that no test reads.
pub(super) fn many(changes: &HashSet<PathId>, index: &Index) -> bool {
    if changes.len() < CATCH_UP_PATHS {
        return false;
    }
    let mut keyed = HashSet::new();
    let mut inputs = index.rows().iter().flat_map(|(_, key)| key.inputs.iter());
    inputs.any(|p| changes.contains(p) && keyed.insert(*p) && keyed.len() == CATCH_UP_PATHS)
}

/// What each revision since the last list changed, the start's own among them:
/// a checkout or a pull is no edit (032-734). Whether its paths are of keys shows
/// in the next list, which can hold files that it added.
#[derive(Default)]
pub(super) struct Moves {
    large: Vec<HashSet<PathId>>,
    /// Changed last by a revision too small for that.
    edits: HashSet<PathId>,
}

impl Moves {
    pub fn note(&mut self, changes: impl Iterator<Item = PathId>) {
        let changes: HashSet<_> = changes.collect();
        if changes.len() < CATCH_UP_PATHS {
            self.edits.extend(changes);
        } else {
            self.edits.retain(|p| !changes.contains(p));
            self.large.push(changes);
        }
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    /// The paths that catch up. None: every change is an edit.
    pub fn late(&self, index: &Index) -> Option<HashSet<PathId>> {
        let large = self.large.iter().filter(|paths| many(paths, index));
        let late: HashSet<_> = large.flatten().copied().collect();
        (!late.is_empty()).then(|| &late - &self.edits)
    }
    /// The keys of a file that names none of the changes can have moved with
    /// any of them, so one edit among them makes it an edit's work.
    pub fn catches_up(&self, late: &HashSet<PathId>, changed: &[PathId]) -> bool {
        changed.iter().all(|p| late.contains(p)) && !(changed.is_empty() && !self.edits.is_empty())
    }
}

impl WorktreeEngine {
    /// Before the first step, the oldest first.
    pub fn unanswered(&mut self, revisions: Vec<Unanswered>) -> io::Result<()> {
        for Unanswered {
            revision,
            all,
            paths,
        } in revisions
        {
            let paths = paths.iter().map(|p| self.ledger.intern(p));
            let paths = paths.collect::<io::Result<Vec<_>>>()?;
            let changes = || paths.iter().copied();
            self.changed.extend(changes());
            self.first.note_edit(changes());
            self.earlier.note(true, changes());
            self.moves.note(changes());
            let recorded = changes().map(|p| (p, (revision, all)));
            self.earlier.recorded.extend(recorded);
        }
        Ok(())
    }
    /// An inventory was published, and every change is in it and its misses
    /// were queued.
    pub fn scheduled(&self) -> bool {
        self.inventory.index.is_some()
            && self.changed.is_empty()
            && self.first.changed().is_empty()
            && self.earlier.paths.is_empty()
    }
    /// At an inventory: whether work of the ones before it is left, or a change
    /// that they could not queue the misses of.
    pub fn has_unfinished_work(&self) -> bool {
        self.carried
            || !self.earlier.recorded.is_empty()
            || !self.owed.is_empty()
            || !self.flights.is_empty()
            || self.scheduler.queued().next().is_some()
            || self.scheduler.resting().next().is_some()
            || self.first.queue.owed().next().is_some()
    }
    /// Whether a file that a first inventory finds with changed inputs waits
    /// behind what an edit made now reaches, also when that is catch-up.
    pub(super) fn is_older(&self, inputs: &[PathId]) -> bool {
        let mut changed = inputs.iter().filter(|p| self.changed.contains(p));
        changed.all(|p| self.earlier.contains(p))
    }
}
