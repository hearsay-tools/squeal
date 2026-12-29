//! 032-760. Whoever edits a test waits for its result. Until that is told, the
//! file keeps its origin and its rank, whatever else happens to it: its key
//! moves by itself, its run is overtaken, refused or lost, the settings
//! change, or its runner lists it no more for a while.
use super::*;

impl Origin {
    /// What a queued file keeps: only the edit itself starts the lane's clock.
    pub(super) fn kept(self) -> Self {
        match self {
            Self::EditCatchUp => Self::CatchUp,
            origin => origin,
        }
    }
}

impl Entry {
    /// This entry takes the place of `old`, which has no result yet. Its origin
    /// is the caller's part. `news`: an edit has moved the key.
    pub(super) fn keep(&mut self, old: &Entry, news: bool) {
        // Joins are keyed. A named promotion, unlike a join, follows a rekey.
        self.explicit |= old.explicit && self.work.key == old.work.key;
        self.work.priority = self.work.priority.min(old.work.priority);
        self.work.older |= !news && old.work.older;
        // One that went first for the edit before still does.
        self.work.many = old.work.many && (self.work.many || !news);
        // A run in the background gives way to an edit made during it, and not
        // to the edit that it runs for.
        self.by_edit |= old.by_edit && !matches!(old.phase, Phase::Running(_));
    }

    /// It starts in the background, where a place near the edited file is good
    /// for one run (TS `requeueFile`). Edits cut such runs, and the slowest
    /// files would lead each one, so that the quick ones behind never ran.
    pub(super) fn takes_its_turn(&mut self) {
        if self.origin != Origin::Edit && self.work.priority != Priority::Failing {
            self.work.priority = self.work.priority.max(Priority::Transitive);
        }
    }
}

impl Scheduler {
    /// No runner lists this file now, but its own can come back. Forget it, but
    /// not that somebody waits for it.
    pub fn unlist(&mut self, id: FileId) {
        let left = self.files.get(&id).and_then(Entry::waited_for);
        let left = left.or(self.unlisted.get(&id).copied());
        self.forget(id);
        self.unlisted.extend(left.map(|origin| (id, origin)));
    }

    /// Did an edit without a result wait when `unlist` or new settings took the
    /// file away? True until it is queued again.
    pub fn waits_unlisted(&self, id: FileId) -> bool {
        self.unlisted.contains_key(&id)
    }

    /// This one takes the place of `old`, whose files are queued here again. A
    /// run that ended there can still wait for its save, so no run here gets the
    /// same id (032-602).
    pub fn number_after(&mut self, old: &Self) {
        self.seq = self.seq.max(old.seq);
        self.unlisted.extend(&old.unlisted);
        let waited = |(&id, e): (&FileId, &Entry)| Some((id, e.waited_for()?));
        self.unlisted.extend(old.files.iter().filter_map(waited));
    }
}

impl Entry {
    fn waited_for(&self) -> Option<Origin> {
        (self.phase != Phase::Settled && self.origin != Origin::Backlog).then_some(self.origin)
    }
}
