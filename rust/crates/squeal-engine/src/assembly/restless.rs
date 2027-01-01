//! 032-1394. The engine's part of `listing/restless.rs`: who wrote in a folder
//! that moves all the time, and when it may be listed again.
use super::*;
use squeal_watch::Batch;

/// A moment that came while the folder may not be listed again yet.
const AGAIN_MS: u64 = 250;
/// Names in a hidden folder begin a look no sooner than this after the last one.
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

/// Who ran since the last look. A test that runs for a moment does so between
/// two looks.
#[derive(Default)]
pub(super) struct Ran {
    runs: HashSet<squeal_scheduler::RunId>,
    /// What the tests of those list that are gone since.
    listed: HashSet<Option<PathId>>,
}

impl Ran {
    pub fn begins(&mut self, run: squeal_scheduler::RunId) {
        self.runs.insert(run);
    }
}

impl WorktreeEngine {
    /// A run that leaves `flights`.
    pub(super) fn note_gone(&mut self, flight: &Flight) {
        if !self.ran.runs.remove(&flight.tier.id) {
            return;
        }
        let known = |file| self.first.known(&self.inventory, &self.ledger, file);
        for key in flight.files.iter().filter_map(known) {
            let listed = key.listings.iter().map(|(dir, _)| *dir);
            self.ran.listed.extend(listed);
        }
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
        let patience = self.listed.waits_ms().max(3 * took);
        let lost = std::mem::take(&mut self.rustles.lost_ms);
        // What a run wrote last is found after its end.
        let ran = std::mem::take(&mut self.ran);
        let could_write = |f: &&Flight| f.active() || ran.runs.contains(&f.tier.id);
        let runs: Vec<_> = self.flights.iter().filter(could_write).collect();
        let (ledger, inventory, first) = (&self.ledger, &self.inventory, &self.first);
        let own = |dir: &Path| {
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
            below(&|dir| ran.listed.contains(&dir))
                || files.any(|file| {
                    let key = first.known(inventory, ledger, file);
                    key.is_some_and(|key| below(&|dir| key.lists(dir)))
                })
        };
        (self.listing).note_moves(ledger, pass, self.now, (patience, lost), own);
        let active = self.flights.iter().filter(|f| f.active());
        self.ran.runs = active.map(|f| f.tier.id).collect();
    }

    /// After a whole listing. The runs of the tests that list a folder were
    /// refused while nobody could, and they need not rest for that any more.
    pub(super) fn wake_readers(&mut self) {
        let freed = self.listing.take_freed();
        if freed.is_empty() {
            return;
        }
        let rows = self.inventory.rows();
        let reads = rows.filter(|(.., key)| freed.iter().any(|&dir| key.lists(Some(dir))));
        for id in reads.map(|(id, ..)| id).collect::<Vec<_>>() {
            self.scheduler.end_rest(id);
        }
        self.planner_wake = None;
    }

    /// No event tells that a folder stands still, so a look begins by itself.
    pub(super) fn look_for_still_folders(&mut self) -> io::Result<()> {
        if self.deferred.is_none()
            && self.may_free()
            && self.listing.stands_again(&self.ledger, self.now)?
        {
            self.deferred = Some(Batch {
                reconcile: false,
                paths: vec![],
                lost: None,
            });
            self.seldom.why = Why::Other;
        }
        Ok(())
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
