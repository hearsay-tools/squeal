//! 032-591: a worktree with nothing under way sleeps until something happens
//! instead of looking 40 times a second. Whatever a turn of the owner only
//! finds by looking is a reason not to sleep (NOTES, "Rest").
use super::*;
use std::os::fd::BorrowedFd;

/// Status reads the age of the last observation, so an owner at rest still
/// makes one a second.
const LONGEST: Duration = Duration::from_secs(1);

impl Driver {
    /// What may end the sleep, and its longest time. None: look again at the
    /// step's wake. `analysis`: it is still too. `live`: the store is the
    /// clone's own, where a retry can be asked for.
    pub(super) fn rest<'a>(
        &self,
        j: &'a Journal,
        analysis: bool,
        live: bool,
        now: u64,
    ) -> Option<(Vec<BorrowedFd<'a>>, Duration)> {
        let e = j.engine();
        let quiet = e.control().quiet;
        let still = self.refresh.is_none()
            && self.head.is_none()
            && self.remote.still()
            && self.notes.still()
            && self.git.still()
            && !self.checkpoint.busy()
            && self.claims.still()
            && self.claim_wait.still()
            && self.host.as_ref().is_none_or(host_wait::Desk::still)
            && j.still()
            && analysis;
        if !still {
            return None;
        }
        let engine = e.rest()?;
        let clock = Instant::now();
        let settled = self.settled.as_ref()?;
        let mut left = LONGEST.min(Duration::from_millis(
            engine.until.min(self.due).saturating_sub(now),
        ));
        if !quiet {
            // A quiet worktree has no runners to close and reads no retries.
            if let Some(timeout) = settled.timeout {
                let close = settled.since + timeout;
                left = left.min(close.saturating_duration_since(clock));
            }
            left = left.min(self.retries.wait(live, clock)?);
        }
        (!left.is_zero()).then_some((engine.inputs, left))
    }
}
