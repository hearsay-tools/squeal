use super::*;
use squeal_scheduler::{Ask, Grant};
use squeal_watch::Batch;
use squeal_wire::Event;
use squeal_wire::runner::CancelCause;

impl WorktreeEngine {
    /// Absolute monotonic next wake. `at` is the epoch clock in ms for records and stats.
    pub fn step(&mut self, now: u64, at: i64) -> io::Result<u64> {
        self.step_with(now, at, |ask| Some(Grant::local(ask.want)), |_| {})
    }
    /// Poll rather than waiting on runner replies. Each root has an independent owner loop.
    pub fn step_with(
        &mut self,
        now: u64,
        at: i64,
        grant: impl FnMut(Ask) -> Option<Grant>,
        event: impl FnMut(Event),
    ) -> io::Result<u64> {
        self.step_with_load(now, at, grant, event, || None)
    }

    /// Sample the host once on the tier's launch turn. This evidence is not
    /// the load estimate used to defer work, and polling never resamples it.
    pub fn step_with_load(
        &mut self,
        now: u64,
        at: i64,
        grant: impl FnMut(Ask) -> Option<Grant>,
        mut event: impl FnMut(Event),
        sample: impl FnOnce() -> Option<f64>,
    ) -> io::Result<u64> {
        if now < self.now {
            return Err(io::Error::other("engine monotonic clock went backwards"));
        }
        self.now = now;
        let wake = match self.drive(at, grant, &mut event, sample) {
            Ok(next) => next,
            Err(e) => {
                let message = e.to_string();
                self.count_listing_failure();
                self.loss(message.clone());
                self.problem = Some(message);
                for f in self.flight.iter_mut().chain(&mut self.sibling) {
                    if self
                        .outcomes
                        .pending()
                        .is_none_or(|b| b.run.run_id != f.run)
                    {
                        f.lost(&self.hosts);
                    }
                }
                if let Err(e) = self.retire_hosts() {
                    self.loss(format!("retirement: {e}"));
                }
                self.retry_discovery()
            }
        };
        Ok(self
            .idle_deadline()
            .filter(|d| *d > now)
            .map_or(wake, |d| wake.min(d))
            .min(self.gap_wake()))
    }
    fn retry_discovery(&mut self) -> u64 {
        self.keying.invalidate();
        self.stands = None;
        self.scan = Scan::default();
        self.state = State::Dirty;
        self.watch.request_reconcile();
        self.retry_at = self.now.saturating_add(1000);
        self.retry_at
    }
    pub(super) fn loss(&mut self, message: String) {
        self.last_loss = Some(message);
        self.restart = true;
        self.stands = None;
        for f in self.flight.iter_mut().chain(&mut self.sibling) {
            f.bar_all = true;
        }
    }
    fn drive(
        &mut self,
        at: i64,
        grant: impl FnMut(Ask) -> Option<Grant>,
        event: &mut impl FnMut(Event),
        sample: impl FnOnce() -> Option<f64>,
    ) -> io::Result<u64> {
        let now = self.now;
        // Loss needs neither a live JS host nor rediscovery. Settle the flight
        // even if the user's next edit prevents recovery indefinitely.
        if self.pending().is_none()
            && self
                .flight
                .as_ref()
                .is_some_and(Flight::lost_or_not_started)
        {
            self.finish(at)?;
            return Ok(now);
        }
        self.reap_finished()?;
        if now < self.retry_at {
            return Ok(self.retry_at);
        }
        let more = self.drain(event)?;
        let ended = self.poll_run(event)?;
        self.check_project_nodes();
        let soon = now.saturating_add(5);
        // Continue servicing the native feed during a slow write, but do not
        // observe another pass against the same uncommitted ledger.
        if self.deferred.is_none() {
            self.deferred = self.watch.drain(now);
            if self.deferred.as_ref().is_some_and(|b| b.reconcile) {
                self.reconciling = false;
            }
        }
        // A second reply during writer retry belongs to the next turn.
        // Its own verification starts only after the front result's exact ack.
        if ended && self.outcomes.pending().is_none() && !self.can_verify_tier() {
            let empty_crash = self.can_record_empty_crash();
            if self.can_regrow_routed() {
                self.regrow();
            } else {
                self.relist_run();
                self.state = State::Dirty;
                self.watch.request_reconcile();
            }
            if empty_crash {
                self.learn()?;
                self.finish(at)?;
                return Ok(now);
            }
        }
        if self.pending().is_some() {
            return Ok(soon);
        }
        // An acknowledged conflict already barred the whole tier. Keep its
        // validated reads, but don't wait for a clean tree to reject its results.
        if self.held()
            && self
                .flight
                .as_ref()
                .is_some_and(|f| f.bar_all && !f.active())
        {
            self.learn()?;
            self.finish(at)?;
            return Ok(now);
        }
        if self.watch_check_pending()? {
            return Ok(soon);
        }
        let batch = self.deferred.take();
        let wake = self.watch.next_wake();
        if let Some(mut batch) = batch {
            // A narrow hint cannot replace the full discovery fence.
            batch.reconcile |= self.state == State::Fence;
            self.stage(batch, at)?;
            return Ok(now);
        }
        if more {
            return Ok(now);
        }
        let mut wake = wake;
        let paired = self.sibling.is_some();
        for f in self
            .flight
            .iter_mut()
            .chain(&mut self.sibling)
            .filter(|f| f.active())
        {
            let vitest = matches!(
                self.config.hosts[f.part],
                Spec::Js(squeal_wire::HostRunner::Vitest, _)
            );
            let vitest_batch = vitest && f.tier.kind == squeal_scheduler::Kind::Batch;
            // A backlog tier can run for minutes. Only an edit lists beside
            // it (032-354); the tier keeps its own session through ack.
            // Never a routed or remote host: those keep their own sessions.
            let vitest_backlog = vitest
                && f.tier.kind == squeal_scheduler::Kind::Backlog
                && !f.routed
                // A restart drains the listing hosts while a detached tier runs.
                && matches!(self.hosts.get(f.part), Some(Host::Js(_)));
            if f.bar_all
                // A re-keyed member of a promoted Vitest batch can run at
                // its new key beside the original. Its old key stays barred.
                || (!vitest_batch
                    && self.hold.is_none_or(|t| t <= now)
                    && f.tier.files.iter().all(|id| self.affected.contains(id)))
            {
                f.cancel(&mut self.hosts, now, self.reg.cancel_timeout(), false)?;
            }
            // 011 C4 step 5: once an edit's re-key queues work in its lane,
            // the scheduler cuts this backlog tier and only it. The cut goes
            // to the tier's own session, detached or not, as a signal that
            // names the scheduler's reason, never a stop.
            if vitest
                && f.tier.kind == squeal_scheduler::Kind::Backlog
                && !f.routed
                // Decide only when the cut can be sent: no scheduler record
                // (cancel, 20 s quiet) for a run that has already answered.
                && f.cuttable()
                && !f.bar_all
                && (f.owned.is_some() || self.hosts.get(f.part).is_some())
                && let Some(reason) = self.scheduler.backlog_cancellation(now, f.tier.id)
            {
                let cause = match reason {
                    squeal_scheduler::Cancel::Superseded => CancelCause::Supersession,
                    _ => CancelCause::Backlog,
                };
                f.cut(&mut self.hosts, now, self.reg.cancel_timeout(), cause)?;
            }
            wake = wake
                .min(soon)
                .min(f.tier.deadline.filter(|d| *d > now).unwrap_or(u64::MAX));
            if f.owned.is_some() {
                continue;
            }
            if !(vitest_batch || vitest_backlog) || f.cutting() {
                return Ok(wake);
            }
            // No discovery on a busy adapter. A timer-only reconciliation
            // can wait; an edit or a second pass needs a separate listing.
            if self.state != State::Ready {
                let edited = !self.changed.is_empty()
                    || !self.invalidations.is_empty()
                    || !self.affected.is_empty();
                if !edited && (vitest_backlog || (!paired && !f.paired_batch)) {
                    return Ok(wake);
                }
                let Host::Js(fast) = &self.hosts[f.part] else {
                    unreachable!()
                };
                let listing = self.config.vitest_instance(&self.reg, f.part, fast)?;
                // The running pass keeps its session (including pending
                // events and cancellation receipts) through result ack. The
                // walks are the files', whichever session read them.
                f.owned = Some(std::mem::replace(&mut self.hosts[f.part], listing));
                f.detached = true;
            }
        }
        if self.held() {
            return Ok(wake);
        }
        if self.flight.is_none() {
            if (self.state == State::Dirty || self.tentative_inventory()) && self.remote_gate()? {
                if self.state == State::Dirty {
                    self.poll_dormant();
                }
                return Ok(wake.min(now.saturating_add(100)));
            }
            if self.remote.handle.is_some() {
                self.leave_dormant();
            }
            self.resume_remote()?;
        }
        self.poll_gaps();
        match self.state {
            State::Dirty => {
                self.learn()?;
                self.prepare()?;
            }
            State::Discover => {
                if !self.retiring.is_empty() {
                    return Ok(wake.min(soon));
                }
                if self.hosts.len() < self.config.hosts.len() {
                    let part = self.hosts.len();
                    if self.starts_failed(part) {
                        self.hosts.push(Host::Failed);
                        return Ok(now);
                    }
                    let host = match self.remote.prepared.remove(&part) {
                        Some(host) => Ok(host),
                        None => self.config.start(&self.reg, part, Some(&self.remote)),
                    };
                    match host {
                        Ok(host) => self.hosts.push(host),
                        Err(e) => {
                            if !self.fail_part(part, &e.to_string()) {
                                return Err(e);
                            }
                        }
                    }
                } else if let Some(e) = self.all_failed() {
                    return Err(e);
                } else {
                    let polled = match self.scan.poll(
                        &mut self.hosts,
                        &self.invalidations,
                        self.kit.as_deref_mut().and_then(kit::KitTrace::pending),
                        &self.config,
                        &mut self.remote,
                        self.reg.call_timeout,
                    ) {
                        Ok(polled) => polled,
                        Err(e) => {
                            if self.fail_part(self.scan.part(), &e.to_string()) {
                                return Ok(now);
                            }
                            return Err(io::Error::other(e));
                        }
                    };
                    match polled {
                        scan::Poll::NotPlanned(error) => {
                            // The adapter answered. Retiring it would discard the lane's
                            // reconnect deadline and wake the same guest on every poll.
                            // A flight still needs the ordinary loss and retirement fences.
                            if self.flight.is_some() || self.sibling.is_some() || self.restart {
                                return Err(io::Error::other(error));
                            }
                            self.last_loss = Some(error.to_string());
                            self.problem = Some(error.to_string());
                            return Ok(self.retry_discovery());
                        }
                        scan::Poll::Progressed => return Ok(now),
                        scan::Poll::Waiting => return Ok(wake.min(soon)),
                        scan::Poll::Done => {
                            match self.edit_cuts() {
                                Ok(true) => (),
                                Ok(false) => return Ok(wake.min(soon)),
                                Err((part, e)) => {
                                    if self.fail_part(part, &e.to_string()) {
                                        return Ok(now);
                                    }
                                    return Err(io::Error::other(e));
                                }
                            }
                            self.remote.listing = None;
                            self.invalidations.clear();
                            self.state = State::Fence;
                        }
                    }
                }
            }
            State::Fence => {
                // Always close the discovery window, even when no native hint arrived.
                self.stage(
                    Batch {
                        reconcile: true,
                        paths: vec![],
                        lost: None,
                    },
                    at,
                )?;
            }
            State::Key => self.key()?,
            State::Publish => unreachable!("waiting for inventory ack"),
            State::Ready if self.flight.as_ref().is_some_and(|f| !f.active()) => {
                // A full discovery leaves its scan for complete(). An unchanged
                // local run has only the published index, never a new scan.
                if self.scan.parts.is_empty() {
                    self.verify_tier(at)?;
                    return Ok(now);
                }
                if !self.producer_ready()? {
                    return Ok(wake.min(soon));
                }
                self.complete(at)?;
            }
            State::Ready | State::Quiet => {
                return self.schedule(wake, grant, at, sample);
            }
        }
        Ok(now)
    }
    fn prepare(&mut self) -> io::Result<()> {
        // A parked session has not seen the next listing's invalidations.
        self.close_beside()?;
        let next = Config::read(&self.reg).map_err(|e| self.no_runner(e))?;
        let (nodes, bad) = next.project_nodes();
        let reload = !self.config.same_settings(&next);
        if reload && self.flight.iter().chain(&self.sibling).any(Flight::active) {
            self.invalidate_hosts();
            return Ok(());
        }
        if reload {
            self.stands = None;
            self.remote.prepared.clear();
            if next.loaded.policy.get("remote").unwrap()["allowed"] == Value::Bool(false)
                && let Some(remote) = self.remote.handle.take()
            {
                remote.begin_exit();
                remote.release().map_err(io::Error::other)?;
            }
            self.reschedule
                .extend(self.scheduler.queued().map(|w| w.id));
            for f in self.flight.iter().chain(&self.sibling) {
                self.reschedule.extend(&f.tier.files);
            }
            self.scheduler = next.scheduler().map_err(|e| self.no_runner(e))?;
            self.scheduler.set_idle(self.idle_since.is_some());
            self.scheduler.hold_until(self.hold);
            self.scheduler.note_revision(self.now);
            // Parts and settings changed: judge every runner again.
            self.stop_attempts();
            self.gaps.clear();
            self.config = next;
            self.set_load_per_cpu(self.load_per_cpu)?;
        }
        self.unlisted = None;
        self.record_bad_nodes(bad)?;
        if reload || nodes != self.project_nodes {
            self.project_nodes = nodes;
            self.invalidate_hosts();
        }
        if self.restart {
            self.retire_hosts()?;
            self.invalidations.clear();
            self.restart = false;
        }
        if let Some(edit) = self.kit.as_deref_mut().and_then(kit::KitTrace::pending) {
            edit.include(&mut self.invalidations);
        }
        self.begin_scan();
        self.state = State::Discover;
        Ok(())
    }
}
