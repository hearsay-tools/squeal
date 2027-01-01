//! 032-1220. Where nothing happens, a look at the whole tree comes less often,
//! as in the stable (024 D4.2): a regular one that finds nothing doubles the
//! pause, up to five minutes. Any other look brings the 30 s back: after an
//! event, a loss or a failure, or because somebody asks. So does a watch that
//! may miss something (`Watch::may_wait`).
//!
//! The looks for a run that ended find nothing as a rule. Then the pause stays
//! as it was, and it begins anew: the next regular look comes that much later
//! (032-1284). Such a look can come between two ticks. The last tick of a pause
//! moves up then, so that no pause gets longer than it is.
//!
//! What no event tells is still asked for every 30 s, without the whole tree.
use super::*;
use crate::listing::{GitIndex, IgnoreLists, There};
use squeal_watch::{Batch, RECONCILE};

const LONGEST: u64 = 300_000;

pub(super) struct Seldom {
    pub pause: u64,
    /// The last look that found nothing, on both clocks: the first one stands
    /// still while the computer sleeps.
    last: (u64, i64),
    seen: Option<Seen>,
    /// Who wants the look in `deferred`.
    pub why: Why,
}
/// What alone asks for a look at the tree.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Why {
    Time,
    /// A run that ended, or the listing that it began.
    Run,
    #[default]
    Other,
}
impl Seldom {
    /// After a look that found nothing.
    pub fn after(pause: u64, last: (u64, i64), seen: Option<Seen>) -> Self {
        Self {
            pause,
            last,
            seen,
            why: Why::Other,
        }
    }
}
impl Default for Seldom {
    fn default() -> Self {
        Self {
            pause: RECONCILE,
            last: (0, 0),
            seen: None,
            why: Why::Other,
        }
    }
}

/// Just before that look. A look that finds nothing leaves the listing as it
/// is, with the index that it knew before.
#[derive(PartialEq)]
pub(super) struct Seen {
    index: GitIndex,
    ignores: IgnoreLists,
    /// The folders that tests list.
    folders: Vec<There>,
}

impl WorktreeEngine {
    pub(super) fn seen(&self) -> Option<Seen> {
        Some(Seen {
            index: self.listing.git_index()?,
            ignores: self.listing.ignore_lists()?,
            folders: self.listing.there(&self.ledger)?,
        })
    }

    /// Nothing waits for a look, and the keys stand on the last one.
    fn is_settled(&self) -> bool {
        matches!(self.state, State::Ready | State::Quiet) && self.rests_on_look()
    }

    /// The last inventory was made after a look, and nobody asks for more.
    fn rests_on_look(&self) -> bool {
        self.inventory.index.is_some()
            && !self.inventory.partial
            && !self.restart
            && !self.reconciling
            && !self.withdraw_next
            && self.invalidations.is_empty()
            && self.missing_install().is_none()
            && !self.held()
    }

    /// Since the last look that found nothing.
    fn waited(&self, at: i64) -> u64 {
        let (now, wall) = self.seldom.last;
        let slept = u64::try_from(at.saturating_sub(wall)).unwrap_or(0);
        self.now.saturating_sub(now).max(slept)
    }

    /// Whether the look that is due only closes the listing for a run that has
    /// ended. It can take the files that git named last (032-1220): the look that
    /// judges the run asks again. Not if git was asked so long ago that the next
    /// tick could be too late.
    ///
    /// Any other look that begins or closes a listing can take them too, if git
    /// was asked within the last 30 s: the one after an edit, and the one for a
    /// run whose keys are the first part of a listing (032-1357). So can one that is
    /// only for names which git ignores (032-1401).
    pub(super) fn may_know_files(&self, batch: &Batch, at: i64) -> bool {
        let listing = matches!(self.state, State::Dirty | State::Discover | State::Fence);
        let names = !batch.paths.is_empty() && !batch.reconcile && batch.lost.is_none();
        (listing || names && self.listing.ignores_all(batch))
            && self.listing.asked_within(self.now, Some(at), RECONCILE)
            || self.state == State::Fence
                && self.flights.iter().any(|f| f.covered && !f.aside)
                && self.waited(at) + RECONCILE <= LONGEST
    }

    /// Before a key step: whether git would list what it did for the last look.
    /// Reads what the watch has until now, so a file that came just before it
    /// counts. Nothing may wait for a look.
    pub(super) fn names_stand(&mut self) -> bool {
        self.deferred.is_none()
            && !self.has_rustles()
            && self.listing.asked_within(self.now, None, RECONCILE)
            && self.watch.is_quiet()
    }

    /// What the look in `batch` is for. Takes a regular one out while it is not
    /// due, and the one before the listing for a run if it can find nothing.
    /// The look that closes that listing comes before the keys in any case.
    pub(super) fn look_for(&mut self, batch: &mut Option<Batch>, at: i64) -> Why {
        let why = std::mem::take(&mut self.seldom.why);
        if batch.is_some()
            && why == Why::Run
            // The listing can have begun in the step in which the run ended.
            && matches!(self.state, State::Dirty | State::Discover)
            && self.watch.may_skip()
            && self.rests_on_look()
            // The next tick is still in time.
            && self.waited(at) + RECONCILE <= LONGEST
            && !self.unseen_move().unwrap_or(true)
        {
            *batch = None;
            // As after a look that found nothing: until the new keys are there,
            // the old ones answer for no file that could have moved since.
            self.keying.invalidate();
        }
        if batch.is_none() || why != Why::Time {
            return why;
        }
        if !self.is_settled() {
            return Why::Other;
        }
        // The ticks come a little late, so half of one is close enough.
        let first = self.seldom.pause == RECONCILE && self.seldom.seen.is_none();
        let left = self.seldom.pause.saturating_sub(self.waited(at));
        if first || left <= RECONCILE / 2 {
            return Why::Time;
        }
        // An error is for the look to report.
        if self.unseen_move().unwrap_or(true) {
            return Why::Other;
        }
        *batch = None;
        self.watch.look_within(left);
        Why::Time
    }

    pub(super) fn look(&mut self, batch: Batch, at: i64, why: Why) -> io::Result<()> {
        if why == Why::Other {
            return self.stage(batch, at);
        }
        let (mut pause, mut last) = (self.seldom.pause, self.seldom.last);
        let (seen, asked) = (self.seen(), self.listing.git_looks());
        self.stage(batch, at)?;
        // Without a question to git it finds less, so it ends no pause.
        if self.listing.git_looks() != asked {
            last = (self.now, at);
        }
        if why == Why::Time {
            if !self.is_settled() {
                return Ok(());
            }
            pause = (2 * pause).min(LONGEST);
        }
        let nothing = |pass: &PendingPass| pass.found_nothing(&self.ledger);
        if self.pass.as_ref().is_some_and(nothing) {
            self.seldom = Seldom::after(pause, last, seen);
        }
        Ok(())
    }

    /// Another commit, index or list of ignored files, a name in a folder that a
    /// test lists and git ignores, or something outside the tree: packages,
    /// linked folders, files and settings. The runners were asked already
    /// (`watch_check_pending`).
    fn unseen_move(&mut self) -> io::Result<bool> {
        let root = self.reg.env.root();
        let seen = self.seen();
        let head = self.ledger.head().and_then(|h| h.head.as_deref());
        let index = self.inventory.index.as_ref();
        Ok(seen.is_none()
            || seen != self.seldom.seen
            || index.is_none_or(|index| index.switched(root).is_some())
            || !head.map_or(Ok(false), |head| self.listing.head_is(head))?
            || self.install_moved()?
            || self.environment_moved()?)
    }
}
