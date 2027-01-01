//! 032-1076. A background run that an edit cut has ended, and an edit's own
//! part is listed and run first. That part does not hold the files of the run
//! and cannot judge them. So the run waits aside, and the first whole listing
//! that begins after its end judges it, as if there had been no first part.
//!
//! The same for a run that ended well, before the edit or while the listing goes
//! on (032-1377), if nobody waits for its answer (032-1384).
//!
//! It stays in `flights`, behind all others, so whatever bars the open runs
//! bars it too. No early place asks for it: without a key nothing is accepted.
use super::*;
use crate::listing::Pass;

/// An edit makes two listings, so about three edits. Then a run that was cut is
/// given up, and its files are queued again. One that came to its end waits on:
/// it has all its results, and would do the whole work again (032-1384).
const LISTINGS: u8 = 6;

/// How long a run that ended well lets edits go first. Then one listing is of
/// everything at once, also if an edit is due: the run can have failures to tell.
const YIELDS_MS: u64 = 30_000;

impl Flight {
    /// No edit cut it, and it has a result for each of its files.
    pub(super) fn ended_well(&self) -> bool {
        !self.active() && self.clean()
    }
    pub(in crate::assembly) fn waits_again(&mut self) {
        if self.aside {
            self.waited = self.waited.saturating_add(1);
            self.given_up |= self.waited > LISTINGS && !self.clean();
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

    /// Every open run has ended, or gave way to the edit. False while one still runs: its end
    /// begins the listing anew, and the edit gets its place then.
    pub(super) fn set_cut_runs_aside(&mut self, due: bool) -> bool {
        if self.flights.iter().any(Flight::active) {
            self.first.due = due;
            return false;
        }
        for f in &mut self.flights {
            if f.ended_well() {
                let until = self.now.saturating_add(YIELDS_MS);
                f.yields_until.get_or_insert(until);
            }
            eprintln!("ASIDE {} {:?}",f.clean(),f.files);
            f.aside = true;
            // It ran, and no result of it needs that place again. Without an
            // offer from the pool it could not take one.
            f.left_place = true;
        }
        true
    }

    /// A command waits for a result of this run, by name or after an edit.
    pub(super) fn is_awaited(&self, f: &Flight) -> bool {
        let named = |file: &TestFileRef| self.raised.contains(&file.path);
        f.files.iter().any(named) || self.awaited().any(|file| f.files.contains(file))
    }

    /// The first part of an earlier edit is published. Whether the runs that ended
    /// well and wait aside let this edit go first too, and then how long from now if
    /// an edit ended the list whose turn it was. Not if somebody waits for one of
    /// them: only a list of everything brings that answer.
    pub(super) fn ended_yield_again(&mut self, pick: &Pick) -> bool {
        let ended = |f: &&Flight| f.aside && f.ended_well();
        let mut aside = self.flights.iter().filter(ended).peekable();
        if aside.peek().is_none() {
            return true;
        }
        if !self.remote.owed.is_empty() || aside.any(|f| self.is_awaited(f)) {
            return false;
        }
        let files = |i: &Inventory| i.files(&self.ledger).map(|(_, f)| f).collect::<Vec<_>>();
        let files = self.last_whole().map(files).unwrap_or_default();
        if self.outlasts_ended(&pick.of(&files)) {
            return false;
        }
        let until = self.now.saturating_add(YIELDS_MS);
        for f in self
            .flights
            .iter_mut()
            .filter(|f| f.aside && f.ended_well())
        {
            f.yields_until.get_or_insert(until);
        }
        true
    }

    /// Before a listing begins. A run has let edits go first for long enough, so
    /// this one is of everything. An edit that ends it goes first again.
    pub(in crate::assembly) fn end_yield(&mut self) {
        let due = |f: &&mut Flight| f.yields_until.is_some_and(|until| until <= self.now);
        let due = self.flights.iter_mut().filter(due);
        if due.map(|f| f.yields_until = None).count() == 0 {
            return;
        }
        (self.first.due, self.first.beside) = (false, false);
        self.first.after_cut = None;
        if self.first.open {
            let left_out = self.first.left_out;
            let kept = self.restore_first();
            if left_out {
                self.cache = kept;
            }
        }
    }

    /// One of these tests is known to take longer than an ended run may wait.
    pub(super) fn outlasts_ended(&self, files: &[TestFileRef]) -> bool {
        let long = |file: &TestFileRef| {
            let known = self.outcomes.known(&self.ledger, file);
            let ms = known.and_then(plan::duration);
            let id = || self.last_whole()?.id(&self.ledger, file);
            let ms = ms.or_else(|| self.times.get(id()?));
            ms.is_some_and(|ms| ms > YIELDS_MS)
        };
        self.flights.iter().any(Flight::ended_well) && files.iter().any(long)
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
