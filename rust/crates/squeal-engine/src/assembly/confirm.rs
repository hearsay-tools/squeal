//! Compare a published selection before spending a denial. No store reads or
//! writes while waiting for the producer. Keep the final disk pass for ack.
use super::*;
use crate::{install::DiskInstall, listing::Pass};
use std::time::Instant;

impl WorktreeEngine {
    /// Only live, complete local JS sessions can refresh by comparison alone.
    /// A native graph probe runs between reading the producer and confirming
    /// it for a denial. Skipping that probe can miss a late install or image change.
    pub fn can_confirm_refresh(&self) -> bool {
        !self.tentative_inventory()
            && self.hosts.len() == self.config.hosts.len()
            // Every live JS part gets a cache entry at publication, even
            // if none of its walks are reusable. Drift revokes that proof.
            && self.cache.len() == self.hosts.iter().filter(|h| !matches!(h, Host::Failed)).count()
            && self.hosts.iter().all(|h| match h {
                Host::Js(_) => h.omitted() == 0,
                Host::Failed => true,
                _ => false,
            })
    }

    /// A JS listing is due or under way, here or on an awake routed lane. A
    /// reader that arrives now can wait for its publication and compare that
    /// with the producers and disk, as for one published before the call.
    /// Asking for another pass adds no proof, and frequent readers would keep
    /// the listing from ever finishing (032-525). That holds as well for the
    /// listing that follows a failed step: its problem stays until it ends
    /// (032-546). A native graph cannot be compared, so its reader still needs
    /// a new pass.
    pub fn can_join_discovery(&self) -> bool {
        !self.control().ready
            && self.state != State::Quiet
            && !self.held()
            && !self.tentative_inventory()
            && self
                .remote()
                .is_none_or(|r| !r.dormant() && r.why().is_none())
            && self.config.hosts.iter().all(|h| matches!(h, Spec::Js(..)))
    }

    /// Compact status may wait for routed JS discovery and compare its
    /// publication with disk. This does not grant incremental scan reuse,
    /// confirm native graphs or let a tentative dormant listing certify a pass.
    pub fn can_compare_routed_status(&self) -> bool {
        !self.tentative_inventory()
            && self
                .remote()
                .is_some_and(|r| !r.dormant() && r.why().is_none())
            && self.hosts.len() == self.config.hosts.len()
            && self.hosts.iter().all(|h| {
                matches!(h, Host::Routed(r) if r.native.is_none())
                    && h.healthy()
                    && h.omitted() == 0
            })
    }

    /// Synchronous convenience for callers without an owner loop.
    pub fn confirm_inputs(&mut self, at: i64) -> io::Result<bool> {
        let end = Instant::now() + self.reg.call_timeout;
        loop {
            if let Some(ok) = self.poll_confirm_inputs(at, end)? {
                return Ok(ok);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    pub(super) fn withdraw_producers(&mut self) {
        self.withdraw_next = true;
        self.invalidate_hosts();
        self.reconcile();
    }
    pub(super) fn watch_check_pending(&mut self) -> io::Result<bool> {
        if matches!(self.state, State::Quiet | State::Ready)
            && self
                .deferred
                .as_ref()
                .is_some_and(|b| b.reconcile && b.paths.is_empty())
        {
            match self.producers_current(None)? {
                None => return Ok(true),
                Some(false) => {
                    self.withdraw_next = true;
                    self.invalidate_hosts();
                }
                Some(true) => (),
            }
        }
        Ok(false)
    }
    /// Poll with the original absolute deadline until Some. Abandon a pending
    /// request explicitly if its caller goes away.
    pub fn poll_confirm_inputs(&mut self, at: i64, end: Instant) -> io::Result<Option<bool>> {
        self.poll_confirmation(at, end, true)
    }
    /// The same for a caller that has just confirmed this publication. While
    /// the watch has heard nothing, trust it for the files it watches. Compare
    /// what it cannot vouch for: the producers, the environment with its
    /// install, git's own state and the exact inputs beyond a boundary (032-549).
    pub fn poll_reconfirm_inputs(&mut self, at: i64, end: Instant) -> io::Result<Option<bool>> {
        self.poll_confirmation(at, end, false)
    }
    fn poll_confirmation(&mut self, at: i64, end: Instant, all: bool) -> io::Result<Option<bool>> {
        if Instant::now() >= end {
            self.abandon_confirmation();
            return Err(io::ErrorKind::TimedOut.into());
        }
        let control = self.control();
        if !self.comparable() || control.quiet {
            self.abandon_confirmation();
            return Ok(Some(false));
        }
        let result = self.compare(at, end, all);
        if let Err(error) = &result {
            if error.kind() == io::ErrorKind::TimedOut {
                self.abandon_confirmation();
            } else {
                self.withdraw_producers();
            }
        }
        result
    }
    /// Whether an input that the published keys hold as absent exists now, at a
    /// path the listing does not look at: git says nothing when one appears in
    /// a nested checkout. A new publication withholds that read, so one file
    /// withdraws the keys once. A failed look is keying's to report.
    pub(super) fn absent_input_appeared(&self, pass: &Pass) -> io::Result<bool> {
        let Some(index) = &self.inventory.index else {
            return Ok(false);
        };
        // Between a withdrawal and the next publication nothing rests on them.
        if !index.fresh(&self.ledger)
            && self.state != State::Quiet
            && self.standing() != Standing::Yes
        {
            return Ok(false);
        }
        let mut inputs = pass
            .unseen()
            .iter()
            .filter(|id| index.reads(**id))
            .peekable();
        if inputs.peek().is_none() {
            return Ok(false);
        }
        let source = DiskInstall::new(self.reg.env.root())?;
        for &id in inputs {
            let Ok(path) = str::from_utf8(self.ledger.paths().require(id)?) else {
                continue;
            };
            if source.holds(path).unwrap_or(true) {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn comparable(&self) -> bool {
        let c = self.control();
        c.ready || c.standing == Standing::Yes
    }
    fn compare(&mut self, at: i64, end: Instant, all: bool) -> io::Result<Option<bool>> {
        let Some(current) = self.producers_current(Some(end))? else {
            return Ok(None);
        };
        // environment_moved includes Config::read and same_settings, even for
        // changes outside the files reported by git.
        let moved = !current || self.environment_moved()? || !self.check_project_nodes();
        if Instant::now() >= end {
            if moved {
                self.withdraw_producers();
            }
            return Err(io::ErrorKind::TimedOut.into());
        }
        let quiet = !all && self.deferred.is_none() && !self.watch.stirred();
        let unwatched = if quiet {
            self.listing.unwatched(&self.ledger)?
        } else {
            None
        };
        let batch = if let Some(hints) = unwatched {
            hints
        } else {
            // Flush even debouncing hints *before* the observation. Events arriving
            // during the pass belong to the next turn. Keep the batch on failure.
            self.watch.request_reconcile();
            let mut batch = self.watch.drain(self.now).expect("forced full watch drain");
            if let Some(deferred) = self.deferred.take() {
                batch.paths.extend(deferred.paths);
                batch.paths.sort_unstable();
                batch.paths.dedup();
                batch.lost = deferred.lost.or(batch.lost);
            }
            batch
        };
        self.listing.set_deadline(Some(end));
        let pass = self.observe(&batch, at);
        if pass.is_err() {
            self.deferred = Some(batch);
        }
        self.listing.set_deadline(None);
        // A timeout cannot erase evidence already observed before the disk pass.
        if moved
            && pass
                .as_ref()
                .is_err_and(|e| e.kind() == io::ErrorKind::TimedOut)
        {
            self.withdraw_producers();
        }
        let mut check = pass?;
        check.environment_confirmed = !moved;
        if moved {
            self.invalidate_hosts();
            check.force_withdrawal = true;
        } else if !check.withdraws(&self.ledger) {
            if Instant::now() >= end {
                return Err(io::ErrorKind::TimedOut.into());
            }
            return Ok(Some(self.comparable()));
        }
        self.pass = Some(check);
        self.submit()?;
        Ok(Some(false))
    }
}
