//! 032-525: what a hook may still tell while a finished run settles.
//!
//! After the last test of a routed run ends, its lane lists again and every
//! file is keyed again before the run is acknowledged: seconds, on a large
//! repository. The publication from before stays true for the files it names
//! until something moves it. A hook compares it with the disk, as it does
//! while the tests execute, and does not wait for its replacement. The files
//! of the finished run stay `Running` throughout.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Standing {
    /// No finished routed run, or its publication is in doubt.
    No,
    /// The next step or two decide: the run's own result, or a new pass.
    Soon,
    /// Compare with the disk before use, like any other publication.
    Yes,
}

impl WorktreeEngine {
    pub(super) fn standing(&self) -> Standing {
        let Some(f) = self.flight.as_ref().filter(|f| f.routed && !f.active()) else {
            return Standing::No;
        };
        if self.stands != Some(self.withdrawals)
            || self.sibling.is_some()
            || self.state == State::Quiet
            || self.problem.is_some()
            || self.restart
            || self.withdraw_next
            || self.held()
            || self.tentative_inventory()
            || self.scan.moved()
            || !self.changed.is_empty()
            || !self.invalidations.is_empty()
            || !self.affected.is_empty()
            || self.hosts.len() != self.config.hosts.len()
            // Only a native graph needs its producer asked before a verdict.
            || !self.hosts.iter().all(|h| {
                (matches!(h, Host::Js(_))
                    || matches!(h, Host::Routed(r) if r.native.is_none()))
                    && h.healthy()
                    && h.omitted() == 0
            })
        {
            return Standing::No;
        }
        // What the run read can be an input of every file. Learn it first.
        let read = f.learned.is_none()
            && f.report.as_ref().is_some_and(|v| {
                v.get("observed").is_some() || v.get("environmentObserved").is_some()
            });
        let listing = matches!(self.state, State::Discover | State::Fence | State::Key);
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

    /// The view of a hook read. Only for a caller that compares it with disk.
    pub fn hook_view(&self) -> StatusView<'_> {
        StatusView::new(self, self.standing() == Standing::Yes)
    }
}
