//! A named wait for many files, as for a folder or for all that read one module
//! (032-1034). A named file runs like an edit's: a few of them in one run, and
//! the next run after the save of this one. That is soon for a few files. For
//! many it is slower than the slots, which start the next file at once and save
//! several together. So many files of a runner with slots go there, before
//! everything else that waits in the background.
use super::*;

/// More files than so many of an edit's runs take.
const RUNS: usize = 4;

impl Scheduler {
    pub(super) fn are_many(&self, files: impl Iterator<Item = FileId>) -> bool {
        let queued = files.filter_map(|id| self.files.get(&id));
        let slots = queued.filter(|e| e.phase == Phase::Queued && e.work.slot.is_some());
        slots.count() > RUNS * self.slots()
    }
}

impl Entry {
    pub(super) fn is_broad(&self) -> bool {
        self.batch.is_some() && self.broad
    }

    /// Its place is that of the first wait that names it, but a wait for few
    /// files does not stay behind one for many.
    pub(super) fn join(&mut self, rank: u64, broad: bool) {
        self.wake_claim();
        self.explicit = true;
        let broad = broad && self.work.slot.is_some();
        if self.batch.is_none() || (self.broad && !broad) {
            (self.batch, self.broad) = (Some(rank), broad);
        }
    }
}
