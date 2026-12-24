//! 032-560. What changed since the daemon ran last is found by the pass that
//! starts the engine. It runs too, but after an edit that is made now.
use super::*;
use squeal_scheduler::{Origin, Work};

/// From so many paths of keys on, a start's changes are catch-up and no edit
/// (TS `CATCH_UP_KEYED_PATHS`, 011-22).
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
    /// Counts what a key names, so not a document that no test reads.
    pub fn catches_up(&self, index: &Index) -> bool {
        if self.0.len() < CATCH_UP_PATHS {
            return false;
        }
        let mut keyed = HashSet::new();
        let mut inputs = index.rows().iter().flat_map(|(_, key)| &key.inputs);
        inputs.any(|p| self.0.contains(p) && keyed.insert(*p) && keyed.len() == CATCH_UP_PATHS)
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
