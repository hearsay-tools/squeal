//! A pool's tiers between looks: edits, shrink, release, refresh, quiet
//! demand, withdrawal and close (TS `LockFilePool`, 0.1.812).

use super::pool::{EditId, LeaseId, Pool};
use super::{QUIET_DEMAND_WRITE_MS, Update};

impl Pool {
    /// An edit's tier runs `workers` wide: the mark states its CPU and no
    /// demand. `None` without a tree or once closed: no mark, nothing to end.
    pub fn running(&mut self, workers: usize, now: i64) -> Option<(EditId, Update)> {
        if self.closed || !self.cpu.has_tree() {
            return None;
        }
        let edit = EditId(self.bump());
        self.edits.insert(edit, workers.max(1));
        self.activate(now);
        Some((edit, self.republish(now)))
    }

    /// The edit's tier ended. Idempotent.
    pub fn end(&mut self, edit: EditId, now: i64) -> Option<Update> {
        if self.edits.remove(&edit).is_none() || self.closed {
            return None;
        }
        Some(if self.active() {
            self.republish(now)
        } else {
            self.deactivate(now)
        })
    }

    /// The lease keeps at most `workers` permits, at least 1, and its demand
    /// becomes `workers`. Returns how many of its last-taken permits the
    /// caller closes, and the mark update, `None` when nothing changed.
    pub fn shrink(&mut self, lease: LeaseId, workers: usize, now: i64) -> (usize, Option<Update>) {
        let wanted = workers.max(1);
        let Some(held) = self.leases.get_mut(&lease) else {
            return (0, None);
        };
        let returned = held.grant.saturating_sub(wanted);
        held.grant -= returned;
        let unchanged = held.want == wanted;
        held.want = wanted;
        if returned > 0 {
            self.cpu.restart(now);
        }
        if returned == 0 && unchanged {
            return (0, None);
        }
        (returned, Some(self.republish(now)))
    }

    /// The lease ended: the caller closes its permits. Idempotent.
    pub fn release(&mut self, lease: LeaseId, now: i64) -> Option<Update> {
        self.leases.remove(&lease)?;
        if self.leases.is_empty() {
            self.idle_since = Some(now);
        }
        if !self.active() {
            return Some(self.deactivate(now));
        }
        self.cpu.restart(now);
        Some(self.republish(now))
    }

    /// The refresh tick: measure the tree and restate the mark.
    pub fn refresh(&mut self, now: i64) -> Option<Update> {
        if !self.ticking {
            return None;
        }
        self.mark.as_ref()?;
        if let Some(cores) = self.cpu.read(now) {
            self.cpu.measured = Some(cores);
        }
        if self.forget(now) {
            return Some(self.republish(now));
        }
        let cores = self.cores();
        let mark = self.mark.as_mut()?;
        if cores.is_some() {
            mark.cores = cores;
        }
        Some(Update::Write(mark.clone()))
    }

    /// A lane's wait for quiet states `files` backlog files with no grant;
    /// 0 ends it. `None` when the mark need not be written.
    pub fn expect_backlog(&mut self, files: usize, now: i64) -> Option<Update> {
        if self.closed {
            return None;
        }
        let unchanged = files == self.quiet.0;
        if unchanged
            && (files == 0
                || self
                    .quiet
                    .1
                    .is_some_and(|at| now - at < QUIET_DEMAND_WRITE_MS))
        {
            return None;
        }
        self.quiet = (files, Some(now));
        self.forget(now);
        Some(if self.marked() {
            self.publish(self.demand() + self.pending + self.quiet.0, self.in_use())
        } else {
            self.clear()
        })
    }

    /// The caller's last waiting tier was cancelled (032-363 seam, no TS
    /// counterpart: TS forgets it 30 s after its last look). The pending
    /// want goes; with no lease held the wait goes too, while a held lease
    /// keeps `since`, which may state its own partial service. Edits and
    /// quiet demand stay. `None` when nothing waits or once closed.
    pub fn withdraw(&mut self, now: i64) -> Option<Update> {
        if self.closed || (self.since.is_none() && self.pending == 0) {
            return None;
        }
        self.pending = 0;
        if self.leases.is_empty() {
            self.since = None;
            self.slow_waiting = false;
            self.least = 1;
        }
        Some(if self.active() {
            self.republish(now)
        } else {
            self.deactivate(now)
        })
    }

    /// Releases every lease (the caller closes all permits) and clears the mark.
    pub fn close(&mut self, now: i64) -> Update {
        self.closed = true;
        self.leases.clear();
        self.edits.clear();
        self.deactivate(now)
    }
}
