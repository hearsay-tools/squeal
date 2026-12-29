//! Edit attribution for a wait pinned to this registration. A run, a retry,
//! and a changed revision alone do not prove that a file's key moved.
use super::{FileId, HashMap, Phase, Scheduler};

#[derive(Default)]
pub(super) struct Moves {
    pub seq: i64,
    pub files: HashMap<FileId, Move>,
}

/// The latest stretch of edits without an intervening result. A waiter
/// already reading it retains the file even when a later edit replaces it.
#[derive(Clone, Copy, Debug)]
pub struct Move {
    pub first: i64,
    pub last: i64,
    /// Registration-local sequence, not a clock. A move closed after the
    /// first read still counts for news, not for a re-run at the same key.
    pub closed: Option<i64>,
}

impl Moves {
    pub fn open(&mut self, id: FileId, revision: i64) {
        let entry = self.files.entry(id).or_insert(Move {
            first: revision,
            last: revision,
            closed: None,
        });
        if entry.closed.take().is_some() {
            entry.first = revision;
        }
        entry.last = revision;
    }

    pub fn settle(&mut self, id: FileId, scheduler: &Scheduler) {
        if let Some(entry) = self.files.get_mut(&id)
            && entry.closed.is_none()
            && matches!(
                scheduler.state(id),
                Some((_, Phase::Settled | Phase::Unknown))
            )
        {
            self.seq += 1;
            entry.closed = Some(self.seq);
        }
    }
}
