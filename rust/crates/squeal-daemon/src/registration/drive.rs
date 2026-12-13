use super::*;
use crate::journal::Progress;
use handle::{Call, Command, Counters, Response};
use squeal_engine::assembly::WorktreeEngine;
use std::sync::mpsc::RecvTimeoutError;

#[derive(Default)]
struct Driver {
    counters: Counters,
    refresh: Option<Refresh>,
    settled: Option<Instant>,
    burst: u8,
    burst_at: u64,
}

struct Refresh {
    call: Call,
    // Withdrawal counter at Fresh or terminal Groups dispatch, even if JS
    // finishes during the next step. A Confirm never waits for settlement.
    flight_withdrawals: Option<u64>,
}

impl Refresh {
    fn compares(&self) -> bool {
        self.flight_withdrawals.is_some() || matches!(self.call.command, Command::Confirm { .. })
    }
}

impl Owner {
    pub(super) fn drive(&self, j: &mut Journal, admission: &mut Admission) -> io::Result<()> {
        let mut driver = Driver::default();
        let mut delay = Duration::ZERO;
        while !self.mail.stopped() {
            // Exactly one call between steps, including on an immediate wake.
            let input = match self.mail.rx.recv_timeout(delay) {
                Ok(call) => Some(call),
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => None,
            };
            if self.mail.stopped() {
                break;
            }
            if j.engine().pending().is_none() {
                j.sync_shared()?;
            }
            if let Some(call) = input
                && !self.mail.stopped()
            {
                driver.control(j.engine_mut(), self, call);
            }
            if self.mail.stopped() {
                break;
            }
            let mut wake = driver.step(j.engine_mut(), &self.pool, admission)?;
            if self.mail.stopped() {
                break;
            }
            #[cfg(test)]
            (self.pool.probe)(faults::Cut::BeforePoll, j);
            match j.poll(epoch()?)? {
                Progress::Idle => (),
                Progress::Pending => {
                    #[cfg(test)]
                    (self.pool.probe)(faults::Cut::Pending, j);
                    wake = wake.min(self.pool.now().saturating_add(5));
                }
                Progress::Committed(news) => {
                    admission
                        .turn(self.pool.now())
                        .finish(j.engine().active_tier());
                    for n in news {
                        driver.counters.notifications =
                            driver.counters.notifications.saturating_add(1);
                        driver.counters.latest = Some((n.id, n.revision));
                    }
                    wake = self.pool.now();
                }
            }
            if self.mail.stopped() {
                break;
            }
            if driver.finish_refresh(j, &self.pool, &self.mail)? {
                wake = self.pool.now();
            }
            driver.idle(j.engine_mut(), self.pool.quiet_after);
            let now = self.pool.now();
            self.mail
                .publish(driver.counters.observe(j.engine().control(), now));
            #[cfg(test)]
            (self.pool.probe)(faults::Cut::Published, j);
            if driver.throttle(now) {
                // recv_timeout alone never parks under a continuous stream of input.
                thread::sleep(Duration::from_millis(1));
            }
            delay = driver.delay(self.pool.now(), wake);
        }
        Ok(())
    }
}

impl Driver {
    fn throttle(&mut self, now: u64) -> bool {
        if self.burst_at != now {
            self.burst_at = now;
            self.burst = 0;
        }
        self.burst = self.burst.saturating_add(1);
        self.burst >= 16
    }

    fn delay(&self, now: u64, wake: u64) -> Duration {
        let ms = wake.saturating_sub(now).min(25);
        let delay = Duration::from_millis(ms);
        self.refresh.as_ref().map_or(delay, |r| {
            delay.min(r.call.deadline.saturating_duration_since(Instant::now()))
        })
    }

    fn step(
        &mut self,
        e: &mut WorktreeEngine,
        pool: &Pool,
        admission: &mut Admission,
    ) -> io::Result<u64> {
        let now = pool.now();
        let at = epoch()?;
        // If launch unwinds, even a provisional offer may have been spent.
        // Suppress Turn's normal withdrawal until the whole admission retires.
        let mut turn = std::mem::ManuallyDrop::new(admission.turn(now));
        let stepped = e.step_with(now, at, |ask| turn.offer(ask), |_| {});
        let decision = std::mem::ManuallyDrop::into_inner(turn).finish(e.active_tier());
        self.counters.unsatisfiable = decision.unsatisfiable;
        Ok(stepped?.min(decision.retry_at.unwrap_or(u64::MAX)))
    }

    fn control(&mut self, e: &mut WorktreeEngine, owner: &Owner, call: Call) {
        let pool = &owner.pool;
        if Instant::now() >= call.deadline {
            let _ = call.reply.try_send(Err(io::ErrorKind::TimedOut.into()));
            return;
        }
        let result = match &call.command {
            Command::Status | Command::Inspect => Ok(self.snapshot(e, pool, &call)),
            // A published comparison must not acquire readiness by stepping
            // past an intervening withdrawal or pending journal write.
            Command::Confirm { pin_idle: true } if !e.control().ready || e.control().quiet => {
                Err(io::ErrorKind::WouldBlock.into())
            }
            Command::Refresh(_) | Command::Evidence | Command::Fresh | Command::Confirm { .. }
                if self.refresh.is_some() =>
            {
                Err(io::ErrorKind::WouldBlock.into())
            }
            Command::Refresh(_) | Command::Evidence | Command::Fresh | Command::Confirm { .. } => {
                let view = e.status_view();
                let flight_withdrawals = (matches!(call.command, Command::Fresh)
                    && view.control().running)
                    .then(|| view.withdrawals());
                let refresh = Refresh {
                    call,
                    flight_withdrawals,
                };
                if !refresh.compares() {
                    e.reconcile();
                    self.active(e);
                }
                self.refresh = Some(refresh);
                return;
            }
            Command::Groups(groups) if groups.settling(e) => {
                let c = e.control();
                if self.refresh.is_some() || c.problem.is_some() || c.conflict {
                    Err(io::ErrorKind::WouldBlock.into())
                } else {
                    self.refresh = Some(Refresh {
                        call,
                        flight_withdrawals: Some(e.status_view().withdrawals()),
                    });
                    return;
                }
            }
            Command::Groups(groups) => {
                groups
                    .queue(e, pool, &owner.mail, call.deadline)
                    .map(|queued| {
                        self.active(e);
                        Response::Queued(queued)
                    })
            }
            Command::Nudge => {
                e.nudge_pending();
                Ok(Response::Queued(0))
            }
            Command::Run(files, ms) => e
                .request(files, pool.now().saturating_add(u64::from(*ms)))
                .map(|()| {
                    self.active(e);
                    self.snapshot(e, pool, &call)
                }),
        };
        let _ = call.reply.try_send(result);
    }

    fn active(&mut self, e: &mut WorktreeEngine) {
        self.settled = None;
        e.set_idle(false);
        e.set_unused(false);
    }

    fn snapshot(&self, e: &WorktreeEngine, pool: &Pool, call: &Call) -> Response {
        let files = matches!(call.command, Command::Status | Command::Refresh(true));
        let view = e.status_view();
        if matches!(
            call.command,
            Command::Evidence | Command::Fresh | Command::Confirm { .. } | Command::Inspect
        ) {
            return Response::Evidence(evidence::capture(
                &view,
                !matches!(call.command, Command::Inspect),
            ));
        }
        let observation = self.counters.observe(view.control(), pool.now());
        if call.project {
            Response::Projected(Snapshot {
                observation,
                detail: files.then(|| projection::detail(&view)),
            })
        } else {
            Response::Full(Snapshot {
                observation,
                detail: files.then(|| e.status()),
            })
        }
    }

    // Copy explicit file detail *before* the final forced snapshot, never
    // between checking the peer stamp and handing back the observation.
    fn finish_refresh(&mut self, j: &mut Journal, pool: &Pool, mail: &Mailbox) -> io::Result<bool> {
        let Some(refresh) = &self.refresh else {
            return Ok(false);
        };
        let call = &refresh.call;
        if Instant::now() >= call.deadline {
            let _ = call.reply.try_send(Err(io::ErrorKind::TimedOut.into()));
            self.refresh = None;
            return Ok(false);
        }
        let view = j.engine().status_view();
        let c = view.control();
        if let Some(withdrawals) = refresh.flight_withdrawals {
            if withdrawals != view.withdrawals() || c.problem.is_some() || c.conflict {
                self.refuse_comparison();
                return Ok(false);
            }
            // A terminal report goes through discovery and inventory ack
            // before result ack. Even a ready inventory here is intermediate.
            if c.running && !c.executing {
                return Ok(false);
            }
        }
        if !c.ready || c.quiet {
            self.refuse_comparison();
            return Ok(false);
        }
        let running = c.running;
        let pin_idle = refresh.flight_withdrawals.is_some()
            || matches!(call.command, Command::Confirm { pin_idle: true });
        if refresh.compares() {
            match j.engine_mut().confirm_inputs(epoch()?) {
                Ok(true) => (),
                Ok(false) => {
                    self.refuse_comparison();
                    return Ok(true); // drive the exact changed pass through the journal
                }
                Err(error) => {
                    j.engine_mut().reconcile();
                    let _ = call.reply.try_send(Err(error));
                    self.refresh = None;
                    return Ok(true);
                }
            }
        }
        if let Command::Groups(groups) = &call.command {
            // The result ack ended this flight. Never treat a joined file as
            // proof that the other names are settled. Submit the full set once.
            if j.refresh_shared()? {
                self.refuse_comparison();
                return Ok(true);
            }
            let result = groups.queue(j.engine_mut(), pool, mail, call.deadline);
            let reply = self.refresh.take().unwrap().call.reply;
            if result.is_ok() {
                self.active(j.engine_mut());
                mail.publish(self.counters.observe(j.engine().control(), pool.now()));
            }
            let _ = reply.try_send(result.map(Response::Queued));
            return Ok(true);
        }
        let mut snapshot = self.snapshot(j.engine(), pool, call);
        if let Response::Evidence(Ok(proof)) = &mut snapshot {
            // Never stamp *after* refresh_shared: that could certify a peer write
            // we have not processed. The final forced check covers this sample.
            let worktree = j.engine().worktree();
            crate::writer::snapshot(&pool.scratch, squeal_store::StoreKind::Main, |tx| {
                proof.stamp(tx, worktree, running, pin_idle)
            })?;
        }
        #[cfg(test)]
        (pool.probe)(faults::Cut::Fresh, j);
        if j.refresh_shared()? {
            self.refuse_comparison();
            return Ok(true);
        }
        let c = j.engine().control();
        let ready = match &snapshot {
            Response::Full(s) => s.observation.ready && s.detail.as_ref().is_none_or(|d| d.ready),
            // Counts and observation use one status view, including its readiness.
            Response::Projected(s) => s.observation.ready,
            Response::Evidence(Ok(s)) => s.fresh,
            Response::Evidence(Err(_)) => true,
            Response::Queued(_) => unreachable!("not a refresh"),
        };
        if c.ready && !c.quiet && ready {
            // A caller can read last() as soon as the reply arrives. Publish
            // the fenced control now; idle may still change it later this turn.
            mail.publish(self.counters.observe(c, pool.now()));
            if Instant::now() < call.deadline {
                let _ = call.reply.try_send(Ok(snapshot));
                #[cfg(test)]
                (pool.probe)(faults::Cut::Replied, j);
            }
            self.refresh = None;
        } else {
            self.refuse_comparison();
        }
        Ok(false)
    }

    fn refuse_comparison(&mut self) {
        if let Some(refresh) = self.refresh.take_if(|r| r.compares()) {
            let _ = refresh
                .call
                .reply
                .try_send(Err(io::ErrorKind::WouldBlock.into()));
        }
    }

    fn idle(&mut self, e: &mut WorktreeEngine, after: Duration) {
        let c = e.control();
        if self.refresh.is_some() || !c.ready || c.running {
            self.settled = None;
            e.set_idle(false);
            return;
        }
        let (quiet, due) = (c.quiet, c.idle_due);
        e.set_unused(true);
        e.set_idle(true);
        let elapsed = self.settled.get_or_insert_with(Instant::now).elapsed();
        if !quiet && (due || elapsed >= after) && e.quiet().is_err() {
            // quiet records the loss and schedules its own reconciliation.
            self.settled = None;
        }
    }
}

#[test]
fn absolute_wakes_charge_elapsed_work_and_limit_even_a_saturated_inbox() {
    let mut driver = Driver::default();
    assert_eq!(driver.delay(50_003, 50_005), Duration::from_millis(2));
    assert_eq!(driver.delay(50_005, 50_005), Duration::ZERO);
    assert_eq!(driver.delay(50_008, 50_005), Duration::ZERO);
    assert_eq!(driver.delay(50_008, u64::MAX), Duration::from_millis(25));
    // Input can end recv_timeout immediately, even with a future engine wake.
    for _ in 0..15 {
        assert!(!driver.throttle(50_010));
    }
    assert!(driver.throttle(50_010));
    assert!(!driver.throttle(50_011));
}
