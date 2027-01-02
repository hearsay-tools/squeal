//! 032-1394. The engine's part of `listing/restless.rs`: who wrote in a folder
//! that moves all the time, and when it may be listed again.
use super::*;
use squeal_watch::Batch;

/// A moment that came while the folder may not be listed again yet.
const AGAIN_MS: u64 = 250;
/// Names in a hidden folder begin a look no sooner than this after the last one. So do
/// moves of one that a test waits for, while somebody waits for that test.
const LOOKS_MS: u64 = 1_000;
/// Hints of names that came or went in a hidden folder. They go into the next
/// look. If each began one there would be time for nothing else.
#[derive(Default)]
pub(super) struct Rustles {
    hints: Option<Batch>,
    from: u64,
    /// How long the looks took that somebody disturbed since the last good one.
    pub lost_ms: u64,
}

impl WorktreeEngine {
    /// Somebody asks for results. Each request that comes to the daemon says so.
    pub fn somebody_asks(&mut self) {
        self.listing.asks(self.now);
    }

    /// Somebody writes in this folder, which the test lists, so it has no key.
    pub(super) fn awaited_folder(&self, file: &TestFileRef) -> Option<&str> {
        let key = self.inventory.index.as_ref()?.get(&self.ledger, file)?;
        let now = Some(self.now);
        (self.listing).hidden_of(&self.ledger, now, |dir| key.lists(dir))
    }
    /// It has no key now, so no run of it counts.
    pub(super) fn lists_hidden(&self, file: &TestFileRef) -> bool {
        let key = (self.inventory.index.as_ref()).and_then(|i| i.get(&self.ledger, file));
        key.is_some_and(|key| {
            let lists = |dir| key.lists(dir);
            self.listing.hidden_of(&self.ledger, None, lists).is_some()
        })
    }

    /// To list a folder again begins a listing, so it ends none, and it takes no
    /// run that has ended its proof.
    fn may_free(&self) -> bool {
        !matches!(self.state, State::Discover | State::Fence | State::Key)
            && self.pending().is_none()
            && self.ended().next().is_none()
    }

    /// Hints that were just read. One of a file that a key has, or git lists,
    /// begins its look at once.
    pub(super) fn set_rustles_aside(&mut self) {
        let rustles = |b: &mut Batch| {
            let mut all = b.paths.iter();
            !b.reconcile
                && b.lost.is_none()
                && !b.paths.is_empty()
                && all.all(|path| self.listing.rustles(&self.ledger, path))
        };
        if let Some(hints) = self.deferred.take_if(rustles) {
            self.listing.doubt_files();
            self.rustles.hints = Some(match self.rustles.hints.take() {
                Some(old) => old.and(hints),
                None => hints,
            });
        }
        let due =
            matches!(self.state, State::Ready | State::Quiet) && self.now >= self.rustles.from;
        if due && self.deferred.is_none() && self.rustles.hints.is_some() {
            self.deferred = self.rustles.hints.take();
            self.seldom.why = Why::Other;
        }
    }

    /// A look is for these too.
    pub(super) fn take_rustles(&mut self, batch: Batch) -> Batch {
        match self.rustles.hints.take() {
            Some(old) => old.and(batch),
            None => batch,
        }
    }
    pub(super) fn has_rustles(&self) -> bool {
        self.rustles.hints.is_some()
    }

    /// Before a look.
    pub(super) fn free_folders(&mut self) {
        let frees = self.may_free();
        self.listing.set_frees(frees);
    }

    /// After a look that succeeded, accepted or not.
    pub(super) fn note_moves(&mut self, pass: &mut crate::listing::Pass) {
        // Moves that come as seldom as the looks, or as the listings that they
        // end, are in a row too.
        let took = self.looks.took.as_millis() as u64;
        self.rustles.from = self.now + took + LOOKS_MS;
        let waits = self.listed.waits_ms();
        let patience = waits.unwrap_or(0).max(3 * took);
        let lost = std::mem::take(&mut self.rustles.lost_ms);
        // It costs somebody too if this look is for an edit, or judges a run: both
        // want a next one then.
        let judges = self.pending().is_some() || self.flights.iter().any(|f| !f.active());
        let edit = !pass.revision().changes().is_empty();
        let cut = waits.is_some() || lost > 0 || judges || edit;
        // What a run wrote last is found after its end, by the look that judges it.
        let could_write = |f: &&Flight| f.active() || self.ran.contains(&f.tier.id);
        let runs: Vec<_> = self.flights.iter().filter(could_write).collect();
        let (ledger, inventory, first) = (&self.ledger, &self.inventory, &self.first);
        let own = reach(ledger, inventory, first, &runs);
        // The look read the folders after this step began, so they have stood still
        // since its end at most.
        let now = self.now + took;
        (self.listing).note_moves(ledger, pass, now, (patience, lost, cut), own);
        let active = self.flights.iter().filter(|f| f.active());
        self.ran = active.map(|f| f.tier.id).collect();
    }

    /// After a listing. In a folder in which a name comes and goes all the time the
    /// result of an earlier run is good again each time it is as it was then. Who
    /// asks is answered, so the folder holds up nobody without end.
    pub(super) fn note_results_that_stand(&mut self) {
        if !self.listing.holds_up() {
            return;
        }
        let stands = |id, name, key: &str| {
            let known = self.outcomes.known_by_id(name);
            known.is_some_and(|known| self.inventory.trusted(id, known, key))
        };
        for (id, name, key) in self.inventory.rows() {
            if stands(id, name, &key.key) {
                self.listing.answers(|dir| key.lists(dir));
            }
        }
    }

    /// After a run. What refused it can be somebody who writes in a folder that
    /// its test lists.
    pub(super) fn suspect_folders(&mut self, ids: &[FileId], files: &[TestFileRef]) {
        let Some(index) = &self.inventory.index else {
            return;
        };
        let files = ids.iter().zip(files);
        for (_, file) in files.filter(|(id, _)| self.scheduler.rests(**id)) {
            if let Some(key) = index.get(&self.ledger, file) {
                self.listing.suspect(key.folders().collect(), self.now);
            }
        }
    }

    /// No event tells that a folder stands still, or that names come there which
    /// git ignores. So a look begins by itself.
    pub(super) fn look_for_still_folders(&mut self) -> io::Result<()> {
        if self.deferred.is_some() || !self.may_free() {
            return Ok(());
        }
        let runs: Vec<_> = self.flights.iter().collect();
        let (ledger, now) = (&self.ledger, self.now);
        let own = reach(ledger, &self.inventory, &self.first, &runs);
        let still = self.listing.looked_twice(ledger, now, own)?;
        let stand = self.listing.stand_still(ledger, now)?;
        // The last write can have come with the last of the runs that were refused, or
        // just after it, and nothing else tells of it or ends the rest.
        let tries = self.try_listers(&still, false);
        let news = self.now >= self.rustles.from && self.listing.has_news(self.now);
        if tries | self.try_listers(&stand, true) || !stand.is_empty() || news {
            self.deferred = Some(Batch {
                reconcile: false,
                paths: vec![],
                lost: None,
            });
            self.seldom.why = Why::Other;
        }
        Ok(())
    }

    /// Nobody writes in these now, so their tests rest no longer. `anew`: somebody
    /// did, and else it can have been the test itself, which one run tells. Whether
    /// there is such a test.
    fn try_listers(&mut self, folders: &[Option<PathId>], anew: bool) -> bool {
        if folders.is_empty() {
            return false;
        }
        let rows = self.inventory.rows().map(|(id, _, key)| (id, key));
        let (ledger, now) = (&self.ledger, Some(self.now));
        let waits = |lists: &dyn Fn(Option<PathId>) -> bool| {
            self.listing.hidden_of(ledger, now, lists).is_some()
        };
        let listers = rows.filter(|(id, key)| {
            self.scheduler.rests(*id)
                && folders.iter().any(|&dir| key.lists(dir))
                // Nor in the others that it lists.
                && !waits(&|dir| key.lists(dir))
        });
        let mut tries = false;
        for id in listers.map(|(id, _)| id).collect::<Vec<_>>() {
            tries |= self.scheduler.try_now(self.now, id, anew);
        }
        if tries {
            self.planner_wake = None;
        }
        tries
    }

    /// The next moment for that.
    pub(super) fn still_wake(&self) -> u64 {
        let rustles = (self.rustles.hints.as_ref()).map_or(u64::MAX, |_| self.rustles.from);
        match self.listing.restless_due().min(rustles) {
            due if due > self.now => due,
            _ => self.now.saturating_add(AGAIN_MS),
        }
    }
}

/// Whether one of these runs can have moved a folder: it has a test that lists it.
fn reach<'a>(
    ledger: &'a Ledger,
    inventory: &'a Inventory,
    first: &'a first::First,
    runs: &'a [&'a Flight],
) -> impl Fn(&Path) -> bool + 'a {
    move |dir| {
        // A test that lists a folder writes below it too.
        let above = dir
            .ancestors()
            .map(|dir| dir.as_os_str().as_encoded_bytes());
        let above: Vec<_> = above.map(|dir| ledger.paths().lookup(dir)).collect();
        // The worktree itself has no id.
        let below = |lists: &dyn Fn(Option<PathId>) -> bool| {
            above.iter().any(|&dir| dir.is_some() && lists(dir)) || lists(None)
        };
        let mut files = runs.iter().flat_map(|f| &f.files);
        files.any(|file| {
            let key = first.known(inventory, ledger, file);
            key.is_some_and(|key| below(&|dir| key.lists(dir)))
        })
    }
}
