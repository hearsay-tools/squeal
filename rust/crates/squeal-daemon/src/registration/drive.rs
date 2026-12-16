mod refresh;
use super::*;
use crate::journal::Progress;
use handle::{Call, Command, Counters, Response};
use squeal_engine::assembly::WorktreeEngine;
use std::sync::mpsc::RecvTimeoutError;

#[derive(Default)]
struct Driver {
    remote: remote::Desk,
    counters: Counters,
    lint: Vec<String>,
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
    pub(super) fn drive(
        &self,
        j: &mut Journal,
        admission: &mut Admission,
        mut analysis: analysis::Analysis,
    ) -> io::Result<()> {
        let mut driver = Driver::default();
        driver.remote.exiting = j.engine().remote().cloned();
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
            driver.remote.tick(self, j.engine_mut())?;
            let mut wake = driver.step(j.engine_mut(), &self.pool, admission)?;
            if self.mail.stopped() {
                break;
            }
            #[cfg(test)]
            (self.pool.probe)(faults::Cut::BeforePoll, j);
            analysis.before_poll(j.engine())?;
            match j.poll(epoch()?)? {
                Progress::Idle => (),
                Progress::Pending => {
                    #[cfg(test)]
                    (self.pool.probe)(faults::Cut::Pending, j);
                    wake = wake.min(self.pool.now().saturating_add(5));
                }
                Progress::Committed(news) => {
                    analysis.committed();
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
            if j.take_coverage_committed() {
                analysis.notify_coverage_committed();
            }
            if !driver.lint.is_empty() {
                analysis.release(&driver.lint);
                driver.lint.clear();
            }
            driver.counters.analysis = analysis.publish(j.engine())?;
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
            delay
                .min(Duration::from_millis(5))
                .min(r.call.deadline.saturating_duration_since(Instant::now()))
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
        let stepped = e.step_with_load(
            now,
            at,
            |ask| turn.offer(ask),
            |_| {},
            || {
                let load = squeal_presence::host::host_load();
                load.one_minute.map(|one| one / load.cpus.max(1) as f64)
            },
        );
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
            Command::Remote(payload) => self
                .remote
                .dispatch(owner, e, payload)
                .map(Response::Remote),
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
            Command::Lint(names, policy) => {
                let view = e.status_view();
                if !view.control().ready || *view.policy() != **policy {
                    Err(io::ErrorKind::WouldBlock.into())
                } else {
                    self.lint = names.clone();
                    Ok(Response::Queued(0))
                }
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
