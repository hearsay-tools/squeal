//! Compare a published selection before spending a denial. No store reads or
//! writes while waiting for the producer. Keep the final disk pass for ack.
use super::*;
use std::time::Instant;

impl WorktreeEngine {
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
    pub(super) fn quiet_check_pending(&mut self) -> io::Result<bool> {
        if self.state == State::Quiet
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
        let control = self.control();
        if !control.ready || control.quiet {
            self.abandon_confirmation();
            return Ok(Some(false));
        }
        if Instant::now() >= end {
            self.withdraw_producers();
            return Ok(Some(false));
        }
        let result = self.compare(at, end);
        if let Err(error) = &result {
            self.withdraw_producers();
            if Instant::now() >= end {
                self.last_loss = Some(format!("confirmation deadline: {error}"));
                return Ok(Some(false));
            }
        }
        result
    }
    fn compare(&mut self, at: i64, end: Instant) -> io::Result<Option<bool>> {
        let Some(current) = self.producers_current(Some(end))? else {
            return Ok(None);
        };
        let moved = !current || self.environment_moved()? || !self.check_project_nodes();
        if Instant::now() >= end {
            self.withdraw_producers();
            return Ok(Some(false));
        }
        self.listing.set_deadline(Some(end));
        let pass = self.full_pass(at);
        self.listing.set_deadline(None);
        let mut check = pass?;
        if moved || Instant::now() >= end {
            self.invalidate_hosts();
            check.force_withdrawal = true;
        } else if !check.withdraws(&self.ledger) {
            return Ok(Some(self.control().ready));
        }
        self.pass = Some(check);
        self.submit()?;
        Ok(Some(false))
    }
}
