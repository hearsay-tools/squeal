//! 032-887: a question that only a new listing answers. Vitest, node:test and
//! Jest on this host compare the published one instead (`confirm.rs`), but no
//! comparison sees a late install or a new image for pytest and a container.
//! Beginning the listing again for each question kept it from ever ending, so
//! it goes on, its runs start, and only then comes the one the question needs.
use super::*;
use std::time::Instant;

#[derive(Default)]
pub(super) struct Listed {
    /// When the last listing began. None for one that asked only for some files.
    began: Option<Instant>,
    /// The same of the published one.
    published: Option<Instant>,
    /// The runs that wait had their turn since that publication.
    offered: bool,
    /// A listing began then, and none was published since.
    waits: Option<Instant>,
}

impl Listed {
    pub fn begin(&mut self, whole: bool) {
        self.began = whole.then(Instant::now);
        self.waits.get_or_insert_with(Instant::now);
    }
    pub fn publish(&mut self) {
        self.published = self.began;
        self.waits = None;
        self.offered = false;
    }
    pub fn offer(&mut self) {
        self.offered = true;
    }
    /// How long a listing was under way without a publication.
    pub fn waits_ms(&self) -> Option<u64> {
        self.waits.map(|at| at.elapsed().as_millis() as u64)
    }
}

impl WorktreeEngine {
    /// Whether a question lets the listing under way end, and the runs of the
    /// published one start, before it asks for its own.
    pub fn answers_in_turn(&self) -> bool {
        self.config.hosts.iter().any(|h| !matches!(h, Spec::Js(..)))
            && self.problem.is_none()
            && self.state != State::Quiet
            && !self.held()
            && !self.tentative_inventory()
            && self
                .remote()
                .is_none_or(|r| !r.dormant() && r.why().is_none())
    }

    /// Whether the published listing began after `asked`.
    pub fn listed_since(&self, asked: Instant) -> bool {
        self.listed.published.is_some_and(|at| at >= asked)
    }

    /// Whether the runs of the published listing had their turn.
    pub fn offered(&self) -> bool {
        self.listed.offered
    }
}
