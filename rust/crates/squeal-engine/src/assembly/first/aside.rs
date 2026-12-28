//! 032-1076. A background run that an edit cut has ended, and an edit's own
//! part is listed and run first. That part does not hold the files of the run
//! and cannot judge them. So the run waits aside, and the first whole listing
//! that begins after its end judges it, as if there had been no first part.
//!
//! It stays in `flights`, behind all others, so whatever bars the open runs
//! bars it too. No early place asks for it: without a key nothing is accepted.
use super::*;
use crate::listing::Pass;

/// An edit makes two listings, so about three edits. Then the run is given up,
/// and its files are queued again.
const LISTINGS: u8 = 6;

impl Flight {
    pub(in crate::assembly) fn waits_again(&mut self) {
        if self.aside {
            self.waited += 1;
            self.given_up |= self.waited > LISTINGS;
            crate::trace::note(format!("RUN {} aside, listing {} given up {}", self.sequence, self.waited, self.given_up));
        }
    }
}

impl WorktreeEngine {
    /// The runs that the present listing can judge.
    pub(in crate::assembly) fn ended(&self) -> impl Iterator<Item = &Flight> {
        self.flights.iter().filter(|f| !f.active() && !f.aside)
    }
    pub(in crate::assembly) fn first_has_ended(&self) -> bool {
        let first = self.flights.first();
        first.is_some_and(|f| !f.active() && !f.aside)
    }

    /// Every open run gave way to the edit. False while one still runs: its end
    /// begins the listing anew, and the edit gets its place then.
    pub(super) fn set_cut_runs_aside(&mut self, due: bool) -> bool {
        if self.flights.iter().any(Flight::active) {
            self.first.due = due;
            return false;
        }
        for f in &mut self.flights {
            if !f.aside {
                crate::trace::note(format!("RUN {} set aside", f.sequence));
            }
            f.aside = true;
            // It ran, and no result of it needs that place again. Without an
            // offer from the pool it could not take one.
            f.left_place = true;
        }
        true
    }

    /// `next` is a first part. It runs its files anew, so an older run no
    /// longer answers for them.
    pub(in crate::assembly) fn part_from_cut_runs(&mut self, next: &Inventory) {
        for f in self.flights.iter_mut().filter(|f| f.aside) {
            let again = f.tier.files.iter().filter(|id| next.contains(**id));
            f.barred.extend(again);
            self.scheduler.wait_aside(f.tier.id);
        }
    }

    /// Somebody asks for new runs of these files. One that waited aside had
    /// ended long before that, and is no answer.
    pub(in crate::assembly) fn answer_anew(&mut self, files: &[TestFileRef]) {
        for f in self.flights.iter_mut().filter(|f| f.waited > 0) {
            for (&id, file) in f.tier.files.iter().zip(&f.files) {
                if files.contains(file) {
                    f.barred.insert(id);
                }
            }
        }
    }

    pub(in crate::assembly) fn waited_aside(&self, id: FileId) -> bool {
        let mut waited = self.flights.iter().filter(|f| f.waited > 0);
        waited.any(|f| f.tier.files.contains(&id))
    }

    /// Which tests this pass reaches by the whole listing from before. The first
    /// part that is published knows only its own.
    pub(in crate::assembly) fn reaches_aside(&self, pass: &Pass) -> Option<Vec<TestFileRef>> {
        let index = self.first.before.as_ref().and_then(|i| i.index.as_ref());
        match index.filter(|_| self.flights.iter().any(|f| f.aside)) {
            None => Some(vec![]),
            Some(index) => index.impact(&self.ledger, pass).ok().map(|i| i.affected),
        }
    }
    pub(in crate::assembly) fn bar_aside(&mut self, reached: Option<Vec<TestFileRef>>) {
        for f in self.flights.iter_mut().filter(|f| f.aside) {
            let Some(reached) = &reached else {
                f.bar_all = true;
                continue;
            };
            let files = f.tier.files.iter().zip(&f.files);
            let barred = files.filter(|(_, file)| reached.contains(file));
            f.barred.extend(barred.map(|(id, _)| *id));
        }
    }
}
