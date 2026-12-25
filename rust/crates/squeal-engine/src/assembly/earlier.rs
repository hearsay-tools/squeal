//! 032-560. What changed since the daemon ran last is found by the pass that
//! starts the engine. It runs too, but after an edit that is made now.
use super::*;
use squeal_scheduler::{Origin, Work};

/// From so many paths of keys on, what a start or one revision changed is
/// catch-up and no edit (TS `CATCH_UP_KEYED_PATHS`, 011-22).
const CATCH_UP_PATHS: usize = 10;

/// Paths that the pass of the start changed, and no pass after it.
#[derive(Default)]
pub(super) struct Earlier(HashSet<PathId>);

impl Earlier {
    /// `first`: nothing was observed before this pass.
    pub fn note(&mut self, first: bool, changes: impl Iterator<Item = PathId>) {
        if first {
            self.0.extend(changes);
        } else {
            for path in changes {
                self.0.remove(&path);
            }
        }
    }
    pub fn contains(&self, path: &PathId) -> bool {
        self.0.contains(path)
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn catches_up(&self, index: &Index) -> bool {
        many(&self.0, index)
    }
}

/// Counts what a key names, so not a document that no test reads.
fn many(changes: &HashSet<PathId>, index: &Index) -> bool {
    if changes.len() < CATCH_UP_PATHS {
        return false;
    }
    let mut keyed = HashSet::new();
    let mut inputs = index.rows().iter().flat_map(|(_, key)| &key.inputs);
    inputs.any(|p| changes.contains(p) && keyed.insert(*p) && keyed.len() == CATCH_UP_PATHS)
}

/// What each revision since the last list changed, while the daemon runs: a
/// checkout or a pull is no edit (032-734). Whether its paths are of keys shows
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
    /// How a file waits that a first inventory finds with changed inputs. Behind
    /// what an edit made now reaches, also when that is catch-up.
    pub(super) fn first_edit_of(&self, inputs: &[PathId], late: bool, work: &mut Work) -> Origin {
        let mut changed = inputs.iter().filter(|p| self.changed.contains(p));
        // A group has its own moments.
        if work.group.is_some() || !changed.all(|p| self.earlier.0.contains(p)) {
            return Origin::Edit;
        }
        work.older = true;
        if late { Origin::CatchUp } else { Origin::Edit }
    }
}
