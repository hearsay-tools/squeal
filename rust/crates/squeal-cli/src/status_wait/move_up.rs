//! 032-635: a wait's two questions to run files sooner, which can come more
//! than once. The first look can meet a daemon that is busy for that moment.
//! Asked only then, the files stay in catch-up's quiet wait, longer than most
//! waits, or for ever in a manual group. So a busy daemon, which did nothing,
//! is asked again at the next look, and once it took a question it is not
//! asked that one again. The two are apart: a look asks each that is open.
use super::*;
use squeal_store::repos::TestFileRef;
use std::{collections::HashSet, io};

/// How the last asking of one of them ended.
#[derive(Default)]
struct Question {
    busy: bool,
    /// Told when it came: the next look would meet it too.
    refused: bool,
}

/// The daemon's own word that it did nothing yet, not a call without an answer.
pub(super) fn busy(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::WouldBlock && e.raw_os_error().is_none()
}

impl Question {
    fn answered(&mut self, answer: io::Result<()>, what: &str, io: &mut Io<'_>) -> bool {
        self.busy = answer.as_ref().is_err_and(busy);
        let Err(e) = answer else { return true };
        if !self.busy {
            self.refused = true;
            tell(io, what, &e);
        }
        false
    }
}

fn tell(io: &mut Io<'_>, what: &str, why: &dyn std::fmt::Display) {
    let _ = writeln!(io.stderr, "squeal status: {what} not moved up: {why}");
}

const READERS: &str = "readers";
const NAMED: &str = "named test files";

/// One queue-only move of a source path's readers, at the observed revision
/// and keys: no run is asked and no group opened for a reader (spec 032 D15).
/// A new edit puts its readers back into the queue: the wait asks for those.
#[derive(Default)]
pub(super) struct Readers {
    /// The revision the daemon took the question at.
    taken: Option<i64>,
    /// What it took from a look without proof, whose list can have gaps.
    unproven: Option<promote::Readers>,
    question: Question,
    /// The revision of the last proven look that asked, or had nothing to ask.
    looked: Option<i64>,
}

impl Readers {
    /// The same from a look that proved nothing, once for a revision. What
    /// fails here is left to the next synced look, which also tells it.
    pub fn ask_unproven(&mut self, live: &Live, store: &Store, selected: &Selection, end: Instant) {
        let revision = selected.files.first().map(|f| f.row.revision);
        let before = self.unproven.as_ref().map(|r| r.revision);
        if self.question.refused || self.taken == revision || before == revision {
            return;
        }
        if let Ok(readers) = promote::readers(store, selected)
            && !readers.is_empty()
            && readers.move_up(live, end).is_ok()
        {
            self.unproven = Some(readers);
        }
    }

    /// Whether nothing is left to ask at this revision.
    pub fn done(&self, revision: i64) -> bool {
        self.question.refused || self.looked == Some(revision) && !self.question.busy
    }

    /// Whether the daemon took a question now, so that the cut is old.
    pub fn ask(
        &mut self,
        live: &Live,
        store: &Store,
        selected: &Selection,
        end: Instant,
        io: &mut Io<'_>,
    ) -> bool {
        // A synced cut: every selected row carries the one revision.
        let revision = selected.files.first().map(|f| f.row.revision);
        if self.question.refused || self.taken == revision || Instant::now() >= end {
            return false;
        }
        self.question.busy = false;
        self.looked = revision;
        let answer = match promote::readers(store, selected) {
            Ok(readers) if readers.is_empty() || Instant::now() >= end => return false,
            Ok(readers) if self.unproven.as_ref().is_some_and(|u| u.covers(&readers)) => {
                self.taken = revision;
                return false;
            }
            Ok(readers) => readers.move_up(live, end),
            Err(e) => Err(io::Error::other(e)),
        };
        let taken = self.question.answered(answer, READERS, io);
        if taken {
            self.taken = revision;
        }
        taken
    }
}

/// The request to run the files that the first look found queued under their
/// own name, or without a result for `--check`. The daemon keeps their place
/// through a new edit, so what it took is not asked again in this wait.
#[derive(Default)]
pub(super) struct Own {
    open: Vec<TestFileRef>,
    question: Question,
}

impl Own {
    pub fn of(open: Vec<TestFileRef>) -> Self {
        Self {
            open,
            ..Self::default()
        }
    }

    /// Nothing else holds a wait for a file that no one has asked for yet.
    pub fn holds(&self, file: &TestFileRef) -> bool {
        self.question.busy && self.open.contains(file)
    }

    /// Whether nothing is left to ask, but of a busy daemon at the next look.
    pub fn done(&self) -> bool {
        !self.question.busy
    }

    /// The files the daemon took now. `wanted`: those a request still helps.
    pub fn ask<'a>(
        &mut self,
        live: &Live,
        wanted: impl Iterator<Item = &'a TestFileRef>,
        end: Instant,
        io: &mut Io<'_>,
    ) -> Vec<TestFileRef> {
        self.question.busy = false;
        let mut taken = vec![];
        if self.open.is_empty() || self.question.refused {
            return taken;
        }
        let wanted = wanted.collect::<HashSet<_>>();
        let (asked, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.open)
            .into_iter()
            .partition(|f| wanted.contains(f));
        self.open = later;
        for chunk in promote::chunks(&asked) {
            let stop = self.question.refused || self.question.busy || Instant::now() >= end;
            if !stop
                && self
                    .question
                    .answered(live.promote(chunk.to_vec(), end), NAMED, io)
            {
                taken.extend_from_slice(chunk);
            } else {
                self.open.extend_from_slice(chunk);
            }
        }
        taken
    }
}

/// The wait ends: its last questions may still be open.
pub(super) fn unheard(own: &Own, readers: &Readers, io: &mut Io<'_>) {
    for (question, what) in [(&own.question, NAMED), (&readers.question, READERS)] {
        if question.busy {
            tell(io, what, &"the daemon was busy");
        }
    }
}
