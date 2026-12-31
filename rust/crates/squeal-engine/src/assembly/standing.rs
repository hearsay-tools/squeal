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
            || !self.no_edit()
            || self.hosts.len() != self.config.hosts.len()
            // Only a native graph needs its producer asked before a verdict.
            || !self.hosts.iter().all(Host::comparable)
        {
            return Standing::No;
        }
        let read = self.owes_reads();
        // A container that runs tests is not asked for its list before they end.
        let listing = matches!(self.state, State::Discover | State::Fence | State::Key)
            || executing && ended.is_empty() && self.state == State::Dirty
            || self.asks_a_machine();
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

    /// No edit is known since the last publication: none is being taken in, and
    /// no key was withdrawn or will be next. Results may be on their way.
    pub(super) fn no_edit(&self) -> bool {
        self.stands == Some(self.withdrawals)
            && self.state != State::Quiet
            && self.problem.is_none()
            && !self.restart
            && !self.withdraw_next
            && !self.held()
            && !self.tentative_inventory()
            && !self.inventory.partial
            && !self.scan.moved()
            && self.changed.is_empty()
            && self.invalidations.is_empty()
            && self.affected.is_empty()
    }

    /// A run on a machine has ended, and the machine is asked whether its
    /// listing stands (032-1032). As while it lists again, nobody is told that
    /// the engine is ready, but a hook can tell the files that are settled.
    pub(super) fn asks_a_machine(&self) -> bool {
        self.state == State::Ready
            && self.proving.is_some()
            && self.flights.iter().any(|f| f.routed && !f.active())
    }

    /// What an ended run read can be an input of every file. Learn it first.
    fn owes_reads(&self) -> bool {
        self.flights.iter().filter(|f| !f.active()).any(|f| {
            f.learned.is_none()
                && f.report.as_ref().is_some_and(|v| {
                    v.get("observed").is_some() || v.get("environmentObserved").is_some()
                })
        })
    }

    /// The same for the tests of a first part, which was keyed as a whole
    /// listing is. It answers for its own files alone, so only a hook that
    /// names its files may ask. Every edit since then ends it, also of a file
    /// that no listing names yet, and so does a lane that says something else
    /// of these tests now (032-715).
    pub(super) fn first_standing(&self) -> Standing {
        let Some(lanes) = &self.inventory.lanes else {
            return Standing::No;
        };
        if lanes.left()
            || self.stands != Some(self.withdrawals)
            || self.state == State::Quiet
            || self.problem.is_some()
            || self.restart
            || self.withdraw_next
            || self.held()
            || self.tentative_inventory()
            || !self.changed.iter().all(|path| self.first.told(path))
            || self.hosts.len() != self.config.hosts.len()
            || !self.hosts.iter().all(Host::comparable)
        {
            return Standing::No;
        }
        if self.owes_reads()
            || self.reconciling
            || self.deferred.is_some()
            || self.pending().is_some()
        {
            return Standing::Soon;
        }
        Standing::Yes
    }

    /// The view of a hook that names its files. As `hook_view`.
    pub fn named_view(&self) -> StatusView<'_> {
        StatusView::new(self, self.control().named() == Standing::Yes)
    }

    /// A hook can compare a retired listing until its first withdrawal: with
    /// the disk and the local producers, which needs no host (032-1018). A
    /// remote Python that is awake would have to be asked over its connection.
    pub fn can_compare_asleep(&self) -> bool {
        self.state == State::Quiet
            && (self.sleeping_pytest() || !self.remote_pytest())
            && self.published()
            && self.stands == Some(self.withdrawals)
            && self.inventory.quiet_omitted.is_some()
            && !self.withdraw_next
            && !self.inventory.partial
            && !self.tentative_inventory()
    }

    /// For a status that has compared a retired listing: a wake would make the
    /// same keys (032-1264). No comparison of files tells what the keys have of
    /// the repository, or that a machine has another Node by now. That is known
    /// once a worktree of this clone has connected to it.
    pub fn rest_stands(&self) -> bool {
        self.keyed_git()
            .is_none_or(|keyed| keyed.stands(self.reg.env.root()))
            && self.remote.machines_stand()
    }

    /// The view of a status that names its files, once its question has compared
    /// the publication with the disk (032-1264). `rest` is the number that the
    /// comparison of a retired listing gave its caller. Any withdrawal since
    /// ends it, and nobody else sees that listing as current.
    pub fn standing_view(&self, rest: Option<i64>) -> StatusView<'_> {
        let compared = rest == Some(self.withdrawals as i64) && self.can_compare_asleep();
        StatusView::new(self, compared || self.standing() == Standing::Yes)
    }

    /// The view of a hook read. Only for a caller that compares it with disk.
    pub fn hook_view(&self) -> StatusView<'_> {
        StatusView::new(
            self,
            self.can_compare_asleep() || self.standing() == Standing::Yes,
        )
    }
}
