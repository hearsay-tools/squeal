//! 032-1324. What lets a test whose runs are refused wait for hours: only its own
//! writes moved its key, the same ones each time, and it has not failed.
use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The files whose last word was a failure. A refused run is none, whatever the
/// store shows for it.
#[derive(Default)]
pub(super) struct Failing(HashSet<Id>);

impl Failing {
    /// `sure`: also that nothing failed is a word of the test.
    pub fn heard(&mut self, id: &Id, states: &[State], sure: bool) {
        if states.iter().any(|s| s.outcome == Outcome::Fail) {
            self.0.insert(id.clone());
        } else if sure {
            self.0.remove(id);
        }
    }

    pub fn has(&self, id: &Id) -> bool {
        self.0.contains(id)
    }

    pub fn forget(&mut self, id: &Id) {
        self.0.remove(id);
    }
}

impl Selection {
    /// Which names of its key moved: the same number for the same ones.
    pub(super) fn written(
        &self,
        ledger: &Ledger,
        moved: &HashSet<PathId>,
        epoch: u64,
        rest: &Rest,
    ) -> u64 {
        let inputs = self.inputs.iter().copied();
        let late = |p| ledger.moved_at(p).is_none_or(|e| e > epoch);
        let files = inputs.filter(|&p| moved.contains(&p) || late(p));
        let mut files: Vec<_> = files.collect();
        let mut folders: Vec<_> = self.listings.moved(&rest.listings).collect();
        files.sort_unstable();
        folders.sort_unstable();
        let mut hash = DefaultHasher::new();
        (files, folders).hash(&mut hash);
        hash.finish()
    }
}
