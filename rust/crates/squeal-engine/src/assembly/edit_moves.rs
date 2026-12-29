//! Edit attribution for a wait pinned to this registration. A run, a retry,
//! and a changed revision alone do not prove that a file's key moved.
use super::{FileId, HashMap, Phase, Scheduler};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Moves {
    pub seq: i64,
    pub files: HashMap<FileId, Move>,
}

/// The latest stretch of edits without an intervening result.
#[derive(Clone, Debug)]
pub struct Move {
    pub first: i64,
    pub last: i64,
    /// Registration-local sequence, not a clock. A move closed after the
    /// first read still counts for news, not for a re-run at the same key.
    pub closed: Option<i64>,
    /// A wait may have seen the revision but not its first complete page.
    /// Allocate only on reopening. Pages share it until the next reopen.
    pub prior: Option<Arc<Prior>>,
}

#[derive(Clone, Debug, Default)]
pub struct Prior {
    /// [first revision, last revision, resolution sequence], oldest first.
    pub spans: Vec<[i64; 3]>,
    pub dropped_through: i64,
}

impl Moves {
    pub fn open(&mut self, id: FileId, revision: i64) {
        let entry = self.files.entry(id).or_insert(Move {
            first: revision,
            last: revision,
            closed: None,
            prior: None,
        });
        if let Some(seq) = entry.closed.take() {
            let prior = Arc::make_mut(entry.prior.get_or_insert_with(Default::default));
            // Bound memory and the page. A reader overtaken even this far
            // before a complete page cannot use the page to prove quiet.
            if prior.spans.len() == 8 {
                prior.dropped_through = prior.spans.remove(0)[2];
            }
            prior.spans.push([entry.first, entry.last, seq]);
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
