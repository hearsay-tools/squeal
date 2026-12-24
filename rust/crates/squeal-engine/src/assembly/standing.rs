//! 032-525: what a hook may still tell while a finished run settles.
//!
//! After the last test of a routed run ends, its lane lists again and every
//! file is keyed again before the run is acknowledged: seconds, on a large
//! repository. The publication from before stays true for the files it names
//! until something moves it. A hook compares it with the disk, as it does
//! while the tests execute, and does not wait for its replacement. The files
//! of the finished run stay `Running` throughout.
//!
//! The same holds when another worktree's run extends the inputs of some
//! files. Those have no key until the next publication; the others keep theirs.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Standing {
    /// Nothing but the ordinary listing is due, or its publication is in doubt.
    No,
    /// The next step or two decide: the run's own result, or a new pass.
    Soon,
    /// Compare with the disk before use, like any other publication.
    Yes,
}

impl WorktreeEngine {
    pub(super) fn standing(&self) -> Standing {
        let routed = self.hosts.iter().all(|h| matches!(h, Host::Routed(_)));
        let executing = self.flights.iter().any(Flight::active);
        let ended: Vec<_> = self.flights.iter().filter(|f| !f.active()).collect();
        // A local lane lists again within one batch. Not beside its tests.
        let due = if ended.is_empty() {
            !self.grown.is_empty() && (executing || routed)
        } else {
            ended.iter().all(|f| f.routed)
        };
        if !due
            || self.stands != Some(self.withdrawals)
            || self.state == State::Quiet
            || self.problem.is_some()
            || self.restart
            || self.withdraw_next
            || self.held()
            || self.tentative_inventory()
            || self.inventory.partial
            || self.scan.moved()
            || !self.changed.is_empty()
            || !self.invalidations.is_empty()
            || !self.affected.is_empty()
            || self.hosts.len() != self.config.hosts.len()
            // Only a native graph needs its producer asked before a verdict.
            || !self.hosts.iter().all(Host::comparable)
        {
            return Standing::No;
        }
        // What the run read can be an input of every file. Learn it first.
        let read = ended.iter().any(|f| {
            f.learned.is_none()
                && f.report.as_ref().is_some_and(|v| {
                    v.get("observed").is_some() || v.get("environmentObserved").is_some()
                })
        });
        // A container that runs tests is not asked for its list before they end.
        let listing = matches!(self.state, State::Discover | State::Fence | State::Key)
            || executing && ended.is_empty() && self.state == State::Dirty;
        if listing
            && !read
            && !self.reconciling
            && self.deferred.is_none()
            && self.pending().is_none()
        {
            return Standing::Yes;
        }
        Standing::Soon
    }

    /// A first part is no answer for the worktree, but its own files are
    /// published like any other. While the rest is listed they can be compared
    /// with the disk, each for itself (032-584). What moved since then has
    /// withdrawn them. A run that has ended is judged first.
    pub(super) fn part_stands(&self) -> bool {
        let index = self.inventory.index.as_ref();
        self.inventory.partial
            && index.is_some_and(|i| i.fresh(&self.ledger))
            && self.stands == Some(self.withdrawals)
            && self.state != State::Quiet
            && self.problem.is_none()
            && !self.restart
            && !self.withdraw_next
            && !self.reconciling
            && self.deferred.is_none()
            && self.pending().is_none()
            && !self.held()
            && !self.tentative_inventory()
            && !self.first_moved()
            && self.flights.iter().all(Flight::active)
            && self.hosts.len() == self.config.hosts.len()
            && self.hosts.iter().all(Host::comparable)
    }

    /// The view of a hook read. Only for a caller that compares it with disk.
    pub fn hook_view(&self) -> StatusView<'_> {
        StatusView::of_hook(self)
    }
}
