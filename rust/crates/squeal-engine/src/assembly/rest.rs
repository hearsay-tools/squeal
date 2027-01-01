//! 032-591: what a worktree with nothing under way waits for. A step then finds
//! work only after input on one of these descriptors, at `until`, or after a
//! call into the engine. Everything that a step has to look for itself is a
//! reason to answer None.
use super::*;
use std::os::fd::BorrowedFd;

pub struct Rest<'a> {
    /// The next moment that the engine knows of.
    pub until: u64,
    /// Changed files, and the end of each runner.
    pub inputs: Vec<BorrowedFd<'a>>,
}

impl WorktreeEngine {
    /// Ask right after a step. None: step again at its wake.
    pub fn rest(&self) -> Option<Rest<'_>> {
        let planned = self.planner_wake?;
        let still = self.control().ready
            && self.flights.is_empty()
            && self.retiring.is_empty()
            && self.probe.is_none()
            && self.walks.unconfirmed.is_empty()
            && self.remote.handle.is_none()
            && self.hold.is_none_or(|t| t <= self.now)
            && self
                .gaps
                .values()
                .all(|g| g.attempt.is_none() && g.old.is_none() && !g.recovering);
        if !still {
            return None;
        }
        let mut inputs = Vec::with_capacity(1 + self.hosts.len());
        // Without a watcher only the passes tell, and `due` says when.
        if !self.watch.blind() {
            inputs.push(self.watch.input()?);
        }
        for host in &self.hosts {
            match host {
                Host::Js(h) => inputs.push(h.ended()),
                Host::Pytest(w) | Host::Process(w) | Host::Container(w) => inputs.push(w.ended()),
                Host::Failed => (),
                Host::Routed(_) => return None,
            }
        }
        let known = planned.min(self.gap_wake()).min(self.next_reload());
        let until = known.min(self.watch.due()).min(
            self.idle_deadline()
                .filter(|d| *d > self.now)
                .unwrap_or(u64::MAX),
        );
        (until > self.now).then_some(Rest { until, inputs })
    }
}
