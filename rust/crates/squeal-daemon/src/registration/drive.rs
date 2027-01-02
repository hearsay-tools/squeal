mod by_name;
mod checkpoint;
mod claim_wait;
pub(super) mod claims;
mod config;
mod failed;
pub(super) use failed::record_ended;
#[cfg(test)]
#[path = "../../tests/registration/first_edit.rs"]
mod first_edit;
mod git_moves;
mod head;
mod host_slots;
mod host_wait;
#[cfg(test)]
#[path = "../../tests/registration/idle.rs"]
mod idle;
mod kept;
mod last;
mod later;
#[cfg(test)]
#[path = "../../tests/registration/order.rs"]
mod order;
#[cfg(test)]
#[path = "../../tests/registration/quiet.rs"]
mod quiet;
mod refresh;
mod rest;
mod retries;
mod runner_notes;
mod shared_look;
mod watch_limit;
use super::*;
use crate::journal::Progress;
use crate::socket::Explicit;
use handle::{Call, Command, Counters, Response};
use squeal_engine::assembly::{Standing, WorktreeEngine, Write};
use std::collections::VecDeque;

/// More are refused, and the client asks again.
const ASKERS: usize = 16;

#[derive(Default)]
struct Driver {
    remote: remote::Desk,
    retries: retries::Drain,
    checkpoint: checkpoint::Tracker,
    kept: kept::Requests,
    claims: claims::Claims,
    claim_wait: claim_wait::Display,
    failed: failed::Record,
    config: config::Notes,
    notes: runner_notes::Pending,
    git: git_moves::Moves,
    host: Option<host_wait::Desk>,
    counters: Counters,
    refresh: Option<Refresh>,
    /// The look for the report of a commit that a hook asked for.
    head: Option<head::Look>,
    /// Questions that wait for that one. A listing that begins after them
    /// answers them all.
    askers: VecDeque<Call>,
    /// Waits for named files that ask while one of them has its comparison. The next
    /// one answers them all (`drive/shared_look.rs`, 032-1395).
    lasts: VecDeque<Call>,
    /// This turn brought one of them, so more can have come.
    gathers: bool,
    settled: Option<Settled>,
    turns: turns::Turns,
    burst: u8,
    burst_at: u64,
    /// The last step's own next moment: the pool's retry, or the catch-up that
    /// is stated before it is due.
    due: u64,
}

struct Settled {
    since: Instant,
    /// The idle time that closes the runners. None: never.
    timeout: Option<Duration>,
    revision: i64,
    withdrawals: u64,
    events: u64,
    policy: Arc<squeal_policy::LoadedPolicy>,
}

struct Refresh {
    call: Call,
    // Withdrawal counter at Fresh or terminal Groups dispatch, even if JS
    // finishes during the next step. A Confirm never waits for settlement.
    flight_withdrawals: Option<u64>,
    // Unlike Confirm, a refresh follows a failed comparison through publication.
    // It can also wait for a listing that was already under way, then compare.
    try_confirm: bool,
    // A hook on a routed lane found a listing under way. It waits for that
    // publication, then compares it like any other, and never starts a walk.
    joined: bool,
    // Listing failures of every runner that answer this call (003-52).
    failures_due: u64,
    // Only a listing that began after this moment answers.
    since: Option<Instant>,
    // The look for a commit, which nobody waits for. Any other goes first.
    own: bool,
    // Of a `Last`: when its comparison began.
    began: std::cell::Cell<Option<Instant>>,
}

impl Refresh {
    fn compares(&self) -> bool {
        self.flight_withdrawals.is_some()
            || matches!(
                self.call.command,
                Command::Confirm { .. } | Command::Named(_) | Command::Rest | Command::Last
            )
    }
}

impl Owner {
    pub(super) fn drive(
        &self,
        j: &mut Journal,
        admission: &mut Admission,
        mut analysis: analysis::Analysis,
        commit: bool,
    ) -> io::Result<()> {
        let mut driver = Driver::default();
        let mut sharing = shared::Subscription::new(self.mail.bell().clone());
        if self.pool.host.is_some() {
            driver.host = Some(host_wait::Desk::new(self, j.engine(), epoch()?));
            admission.on_answer(self.mail.alarm());
        }
        if self.pool.scratch.is_live() {
            j.engine_mut().require_claims();
            driver.checkpoint.load(self)?;
        }
        driver.remote.exiting = j.engine().remote().cloned();
        self.mail.remote(driver.remote.exiting.is_some());
        let mut later = later::Later::new(&self.pool);
        let mut delay = Duration::ZERO;
        let mut changed = true;
        while !self.mail.stopped() {
            // Exactly one call between steps, including on an immediate wake.
            let rest = if commit || delay.is_zero() || later.waits() {
                None
            } else {
                let still = analysis.still(j.engine().control().quiet);
                driver.rest(j, still, self.pool.scratch.is_live(), self.pool.now())
            };
            #[cfg(test)]
            self.mail.turned();
            let input = match rest {
                Some((inputs, at_most)) => match self.mail.offer(&inputs, at_most, j) {
                    Ok(call) => call,
                    Err(()) => {
                        j.owe_look()?;
                        break;
                    }
                },
                None => self.mail.next(delay),
            };
            let input = driver.next_asker(input);
            driver.gathers = false;
            if self.mail.stopped() {
                break;
            }
            if self.mail.pool_answered() {
                j.engine_mut().pool_answered();
            }
            if j.engine().pending().is_none() {
                j.sync_shared()?;
            }
            if let Some(call) = input
                && !self.mail.stopped()
            {
                if call.command.hook() && j.engine().control().quiet {
                    later.hook(self.pool.now());
                }
                driver.control(j.engine_mut(), self, call, &mut analysis);
            }
            if self.mail.stopped() {
                break;
            }
            driver.remote.tick(self, j.engine_mut())?;
            driver.retries.tick(self, j.engine_mut());
            driver.take_kept(self, j.engine_mut(), &analysis);
            driver.checkpoint.tick(self, j.engine_mut())?;
            driver.claims.tick(&self.pool, j.engine_mut())?;
            if self.pool.scratch.is_live() {
                driver.claim_wait.tick(&self.pool, j.engine_mut());
            }
            // A store-only hook sent no command. Give it the same time for
            // comparison, without restarting the delay on every Stop poll.
            if self.mail.after_rest() && !later.waits() && j.engine().control().missed {
                later.hook(self.pool.now());
            }
            if later.tick(&self.pool, j.engine_mut()) {
                driver.active(j.engine_mut());
            }
            driver.turns.expire(j.engine_mut(), self.pool.now());
            self.mail.steps(Some(Instant::now()));
            let stepped = driver.step(j.engine_mut(), &self.pool, admission);
            self.mail.steps(None);
            let mut wake = stepped?;
            sharing.runs(j.engine());
            if driver.turns.answer(self, j.engine_mut()) {
                wake = self.pool.now();
            }
            driver.failed.tick(self, j.engine())?;
            driver.config.tick(self, j.engine())?;
            failed::note(self, j.engine_mut())?;
            driver.notes.tick(self);
            if let Some(host) = &mut driver.host {
                host.tick(self, self.pool.now(), epoch()?);
            }
            if self.mail.stopped() {
                break;
            }
            #[cfg(test)]
            (self.pool.probe)(faults::Cut::BeforePoll, j);
            // Checkpoint selection still needs the acknowledged closure walks.
            analysis.before_poll(j.engine())?;
            let inventory = matches!(
                j.engine().pending(),
                Some((_, squeal_engine::assembly::Write::Inventory(_)))
            );
            match j.poll_attributed(epoch()?, |e| driver.checkpoint.capture(e))? {
                Progress::Idle => (),
                Progress::Pending => {
                    #[cfg(test)]
                    (self.pool.probe)(faults::Cut::Pending, j);
                    wake = wake.min(self.pool.now().saturating_add(5));
                }
                Progress::Committed(news) => {
                    changed = true;
                    driver.checkpoint.recheck();
                    if inventory
                        && !j.engine().tentative_inventory()
                        && !j.engine().partial_inventory()
                    {
                        self.mail.trace.inventory_ack();
                    }
                    analysis.committed();
                    if !commit && self.pool.scratch.is_live() && !j.engine().partial_inventory() {
                        sharing.update(self, j.engine(), analysis.lists(), inventory);
                    }
                    acknowledged(admission, self.pool.now(), j.engine());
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
            driver.counters.coverage = j.coverage_stats();
            driver.counters.taking = sharing.taking(j.imports_seen());
            if !commit {
                driver.counters.analysis =
                    analysis.publish(j.engine(), driver.counters.coverage)?;
                driver.counters.coverage.passes = analysis.passes();
                analysis.report(&self.pool, j.engine_mut(), false)?;
                wake = wake.min(driver.look_at_head(j.engine_mut(), self, &mut analysis));
            }
            self.mail.trace.observe(j.engine(), changed);
            changed = !j.engine().control().ready;
            if driver.finish_refresh(j, &self.pool, &self.mail, &mut analysis)? {
                wake = self.pool.now();
            }
            let waking = self.mail.after_rest() && !j.engine().control().quiet;
            if commit
                || analysis.preparing()
                || driver.checkpoint.busy()
                || driver.kept.due(j.engine())
            {
                // Quiet discards the inventory needed to finish this comparison.
                driver.active(j.engine_mut());
            } else {
                driver.idle(j.engine_mut(), self.pool.quiet_after, Instant::now());
            }
            j.log_loss();
            let now = self.pool.now();
            self.mail.unwatched(j.engine().watch_limit().is_some());
            let observed = driver.counters.observe(j.engine().control(), now);
            // A listing can queue a test. Let Stop follow it to its result,
            // but never carry the request over to the next rest.
            if waking
                && (observed.quiet
                    || observed.ready && !observed.running && !j.engine().runs_more())
            {
                self.mail.looked();
            }
            let keyed = j.engine().keyed_git();
            driver.git.tick(self, keyed.clone())?;
            self.mail.keyed_git(keyed);
            self.mail.publish(observed);
            #[cfg(test)]
            (self.pool.probe)(faults::Cut::Published, j);
            if driver.throttle(now) {
                // recv_timeout alone never parks under a continuous stream of input.
                thread::sleep(Duration::from_millis(1));
            }
            wake = wake.min(driver.kept.look_at());
            delay = driver.delay(self.pool.now(), wake);
        }
        driver.save_finished(self, j);
        driver.notes.stop(self);
        driver.git.stop(self);
        if let Some(host) = driver.host.take() {
            host.stop(self);
        }
        driver.checkpoint.stop(self)
    }
}

impl Driver {
    /// The next question that waited, when nothing else came in.
    fn next_asker(&mut self, input: Option<Call>) -> Option<Call> {
        if input.is_some() || self.refresh.is_some() {
            return input;
        }
        self.askers.pop_front().or_else(|| self.lasts.pop_front())
    }

    fn throttle(&mut self, now: u64) -> bool {
        if self.burst_at != now {
            self.burst_at = now;
            self.burst = 0;
        }
        self.burst = self.burst.saturating_add(1);
        self.burst >= 16
    }

    fn delay(&self, now: u64, wake: u64) -> Duration {
        if self.refresh.is_none() && !(self.askers.is_empty() && self.lasts.is_empty()) {
            return Duration::ZERO;
        }
        let ms = wake.saturating_sub(now).min(25);
        let delay = Duration::from_millis(ms);
        self.refresh.as_ref().map_or(delay, |r| {
            delay
                .min(Duration::from_millis(5))
                .min(self.until(r).saturating_duration_since(Instant::now()))
        })
    }

    fn step(
        &mut self,
        e: &mut WorktreeEngine,
        pool: &Pool,
        admission: &mut Admission,
    ) -> io::Result<u64> {
        self.step_at(e, pool.now(), epoch()?, admission)
    }

    fn step_at(
        &mut self,
        e: &mut WorktreeEngine,
        now: u64,
        at: i64,
        admission: &mut Admission,
    ) -> io::Result<u64> {
        // 032-382 (TS `#stateQuietDemand`): the held catch-up goes in the
        // pool before the step chooses; 0 withdraws it. Memory only.
        admission.expect_backlog(e.quiet_demand(now).0);
        // If launch unwinds, even a provisional offer may have been spent.
        // Suppress Turn's normal withdrawal until the whole admission retires.
        let mut turn = std::mem::ManuallyDrop::new(admission.turn(now));
        let mut refused = false;
        e.set_asked(self.refresh.is_some() || !self.askers.is_empty() || !self.lasts.is_empty());
        let revision = e.ledger().number();
        let stepped = e.step_collect(
            now,
            at,
            // Poll existing work and watches while the durable row is in flight,
            // but never start a new tier before that write is acknowledged.
            |ask| {
                if self.checkpoint.opening() {
                    refused = true;
                    None
                } else {
                    turn.offer(ask)
                }
            },
            || {
                let load = squeal_presence::host::host_load();
                load.one_minute.map(|one| one / load.cpus.max(1) as f64)
            },
            |text, topic| self.notes.push(at, revision, text, topic),
        );
        let turn = std::mem::ManuallyDrop::into_inner(turn);
        // A refused ask proves demand the pool never saw, and a kept plan
        // demand that it did see.
        let planned = !refused && !e.kept_ask() && !unplanned(&e.control());
        let decision = if !planned {
            turn.interrupted(e.charged_tiers())
        } else {
            turn.finish(e.charged_tiers())
        };
        for (tier, files) in e.tails() {
            admission.tail(tier, files);
        }
        self.counters.unsatisfiable = decision.unsatisfiable;
        let retry = decision.retry_at.unwrap_or(u64::MAX);
        if let Some(host) = &mut self.host {
            host.observe(decision, planned, e, (now, at));
        }
        // The step may have moved or ended a wait: state that now, and wake
        // at the next change instead of polling toward the lead.
        let (files, until) = e.quiet_demand(now);
        admission.expect_backlog(files);
        self.due = retry.min(until.unwrap_or(u64::MAX));
        Ok(stepped?.min(self.due))
    }

    fn control(
        &mut self,
        e: &mut WorktreeEngine,
        owner: &Owner,
        call: Call,
        analysis: &mut analysis::Analysis,
    ) {
        let pool = &owner.pool;
        if Instant::now() >= call.deadline {
            let _ = call.reply.try_send(Err(io::ErrorKind::TimedOut.into()));
            return;
        }
        self.yield_look(e, &call.command, pool.now());
        if call.command.commanded() {
            e.somebody_asks();
        }
        if call.waits {
            e.raise(&call.names);
        }
        let result = match &call.command {
            Command::Remote(payload) => self
                .remote
                .dispatch(owner, e, payload)
                .map(Response::Remote),
            Command::Checkpoint(q) if !q.wait => analysis
                .checkpoint(pool, e, q, &self.counters, call.deadline)
                .map(Response::Checkpoint),
            Command::Status | Command::Inspect => Ok(self.snapshot(e, pool, &call)),
            // A published comparison must not acquire readiness by stepping
            // past an intervening withdrawal or pending journal write.
            Command::Confirm { pin_idle: true, .. }
                if !(e.control().ready || e.control().standing == Standing::Yes)
                    || (e.control().quiet && !e.can_compare_asleep()) =>
            {
                Err(io::ErrorKind::WouldBlock.into())
            }
            Command::Named(_)
                if !(e.control().ready || e.control().named() != Standing::No)
                    || e.control().quiet =>
            {
                Err(io::ErrorKind::WouldBlock.into())
            }
            // A result that was stored since comes with a listing alone.
            Command::Rest if e.control().missed || !e.can_compare_asleep() => {
                Err(io::ErrorKind::WouldBlock.into())
            }
            Command::Refresh(_)
                if self.refresh.as_ref().is_some_and(|r| r.since.is_some())
                    && self.askers.len() < ASKERS =>
            {
                self.askers.push_back(call);
                return;
            }
            Command::Last if self.shares() => {
                self.gathers = true;
                self.lasts.push_back(call);
                return;
            }
            Command::Checkpoint(_)
            | Command::Refresh(_)
            | Command::Evidence
            | Command::Fresh { .. }
            | Command::Confirm { .. }
            | Command::Named(_)
            | Command::Rest
            | Command::Last
                if self.refresh.is_some() =>
            {
                Err(io::ErrorKind::WouldBlock.into())
            }
            Command::Checkpoint(_)
            | Command::Refresh(_)
            | Command::Evidence
            | Command::Fresh { .. }
            | Command::Confirm { .. }
            | Command::Named(_)
            | Command::Rest
            | Command::Last => {
                let view = e.status_view();
                let c = view.control();
                // A hook must not restart a remote walk or wait for a dormant
                // pool to wake. Compare the publication under the same ledger,
                // producer and disk fences as a flight. No ready cut means
                // WouldBlock, never a verdict from the last stored result.
                let compare_remote = e
                    .remote()
                    .is_some_and(|r| !c.quiet || r.dormant() || e.sleeping_pytest());
                let flight_withdrawals = (matches!(call.command, Command::Fresh { .. })
                    && (c.running || compare_remote))
                    .then(|| view.withdrawals());
                // A question beside a run compares the published keys with the
                // disk. A new listing would prove no more, and the results of
                // the run would wait behind it (032-600).
                let join = match &call.command {
                    Command::Checkpoint(q) => q.wait && q.refresh,
                    command => matches!(command, Command::Refresh(false)),
                };
                let routed_status = matches!(call.command, Command::Refresh(false))
                    && !c.quiet
                    && !c.conflict
                    && c.problem.is_none()
                    && e.can_compare_routed_status();
                let listing = matches!(call.command, Command::Fresh { .. } | Command::Refresh(_))
                    && e.can_join_discovery();
                // Beside a flight, or after a failed step on a routed lane, a
                // hook still refuses at once.
                let joined = listing
                    && flight_withdrawals.is_some()
                    && c.problem.is_none()
                    && !c.running
                    && c.standing == Standing::No;
                let join_listing = listing && flight_withdrawals.is_none();
                let try_confirm = routed_status
                    || join_listing
                    || c.ready
                        && !c.quiet
                        && (!c.running || (join && e.can_join_checkpoint()))
                        && !c.pending
                        && e.can_ask_producers()
                        && (matches!(call.command, Command::Fresh { .. } | Command::Refresh(_))
                            || matches!(&call.command, Command::Checkpoint(q) if q.refresh));
                let failures_due = e.listing_failure_due();
                let mut refresh = Refresh {
                    since: None,
                    failures_due,
                    try_confirm,
                    joined,
                    call,
                    flight_withdrawals,
                    own: false,
                    began: Default::default(),
                };
                self.gathers = matches!(refresh.call.command, Command::Last);
                if !refresh.compares() {
                    // An install changes no watched file. Try again now.
                    e.retry_failed();
                    if !try_confirm
                        && !matches!(&refresh.call.command,Command::Checkpoint(q) if !q.refresh && !e.control().quiet)
                    {
                        if e.answers_in_turn() {
                            refresh.since = Some(refresh.call.asked);
                        } else {
                            e.reconcile();
                        }
                    }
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
                        try_confirm: false,
                        joined: false,
                        failures_due: u64::MAX,
                        since: None,
                        own: false,
                        began: Default::default(),
                    });
                    return;
                }
            }
            Command::Groups(groups) => groups
                .queue(e, pool, &owner.mail, call.deadline, analysis)
                .map(|queued| {
                    self.active(e);
                    Response::Queued(queued)
                }),
            Command::Look => {
                e.look_soon();
                Ok(Response::Queued(0))
            }
            Command::Head(head) => {
                self.owe_head(head);
                Ok(Response::Queued(0))
            }
            Command::Nudge => {
                self.turns.forget(e);
                analysis.nudge();
                Ok(Response::Queued(0))
            }
            Command::Explicit(Explicit::Warmup(_)) => {
                self.active(e);
                self.checkpoint.start(owner, e, call);
                return;
            }
            Command::Explicit(Explicit::Checkpoint { .. }) => {
                self.active(e);
                self.start_full(owner, e, call);
                return;
            }
            Command::Explicit(Explicit::Keep(request)) => {
                self.kept.keep(e, request).map(Response::Checkpoint)
            }
            Command::Explicit(Explicit::Page {
                revision,
                offset,
                rest,
            }) => {
                let view = e.standing_view(*rest);
                let c = view.control();
                if c.revision != *revision || *offset as usize > c.files {
                    Err(io::ErrorKind::InvalidInput.into())
                } else if !(c.ready || c.running) || c.quiet || c.conflict {
                    // Beside a run the list can stay open to its end. Its observation
                    // says so, and then this only shows what runs (032-1333).
                    Err(io::ErrorKind::WouldBlock.into())
                } else {
                    // Consult the turn only for a queued pause/stop file,
                    // once per page. The scheduler's cached answer may
                    // predate the hook that ended the turn.
                    let turn = std::cell::OnceCell::new();
                    let paused = || {
                        matches!(
                            turn.get_or_init(|| epoch().and_then(|at| turns::in_turn(
                                &pool.scratch,
                                &owner.id,
                                at
                            ))),
                            Ok(false)
                        )
                    };
                    let detail =
                        projection::page(&view, *offset as usize, analysis.selecting(e), paused);
                    match turn.into_inner() {
                        Some(Err(error)) => Err(error),
                        _ => Ok(Response::Projected(Snapshot {
                            observation: self.counters.observe(c, pool.now()),
                            detail: Some(detail),
                        })),
                    }
                }
            }
            Command::Explicit(Explicit::Holding { revision, files }) => {
                e.await_files(files);
                let holding = e.holding(*revision, files);
                Ok(Response::Checkpoint(
                    squeal_json::object! {"holding"=>holding},
                ))
            }
            Command::Explicit(Explicit::Stored) => e
                .take_stored()
                .map(|listing| Response::Checkpoint(squeal_json::object! {"listing"=>listing})),
            Command::Explicit(action) => match action {
                Explicit::Page { .. }
                | Explicit::Warmup(_)
                | Explicit::Checkpoint { .. }
                | Explicit::Keep(_)
                | Explicit::Claim(_)
                | Explicit::Reserve(_)
                | Explicit::Holding { .. }
                | Explicit::Stored => unreachable!(),
                // Admission only: the walk's outcome reaches the client's own
                // bounded poll, never by holding this owner (032-431).
                Explicit::Wake(full) => {
                    if let Some(fast) = full {
                        self.kept.comes(*fast);
                    }
                    if e.remote().is_some_and(|r| r.dormant()) {
                        e.admit_remote_wake();
                        e.reconcile();
                    } else {
                        e.reach_lost();
                    }
                    Ok(())
                }
                Explicit::Force(files) => e.request_live_forced(files),
                Explicit::Again(files) => e.request_again(files, false),
                Explicit::MoveUp {
                    revision,
                    files,
                    release,
                } => e.move_up(*revision, files, *release).map(drop),
                Explicit::Lint { group, paths } => analysis.release_lint(e, group, paths),
                Explicit::Retries => {
                    self.retries.nudge();
                    if e.control().quiet {
                        e.reconcile();
                    }
                    Ok(())
                }
            }
            .map(|()| {
                self.active(e);
                self.snapshot(e, pool, &call)
            }),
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
        if let Command::Named(files) = &call.command {
            return Response::Evidence(evidence::capture_named(&e.named_view(), files));
        }
        let view = match &call.command {
            command if command.hook() => e.hook_view(),
            // Compared before this answer (`finish_refresh`).
            Command::Refresh(false) | Command::Last => e.standing_view(None),
            _ => e.status_view(),
        };
        if matches!(
            call.command,
            Command::Evidence | Command::Fresh { .. } | Command::Confirm { .. } | Command::Inspect
        ) {
            return Response::Evidence(evidence::capture(
                &view,
                !matches!(call.command, Command::Inspect),
            ));
        }
        let observation = self.counters.observe(view.control(), pool.now());
        if call.project {
            let detail = match files {
                true => Some(projection::detail(&view)),
                false => (!call.names.is_empty()).then(|| projection::named(&view, &call.names)),
            };
            Response::Projected(Snapshot {
                observation,
                detail,
            })
        } else {
            Response::Full(Snapshot {
                observation,
                detail: files.then(|| e.status()),
            })
        }
    }

    fn idle(&mut self, e: &mut WorktreeEngine, after: Duration, now: Instant) {
        let view = e.status_view();
        let c = view.control();
        let busy = self.refresh.is_some() || c.running || self.counters.coverage.pending;
        let policy = view.policy();
        let withdrawals = view.withdrawals();
        // A periodic scan temporarily loses readiness. Its acknowledgement
        // only advances withdrawals for real invalidations, even without a
        // numbered revision. A settings reload replaces the policy Arc.
        if busy
            || self.settled.as_ref().is_some_and(|s| {
                s.revision != c.revision
                    || s.withdrawals != withdrawals
                    || s.events != c.events
                    || !Arc::ptr_eq(&s.policy, &policy)
            })
        {
            self.settled = None;
        }
        if busy || !c.ready {
            e.set_idle(false);
            return;
        }
        let (quiet, due) = (c.quiet, c.idle_due);
        let timeout = quiet_after(&policy, after);
        let settled = self.settled.get_or_insert(Settled {
            since: now,
            timeout,
            revision: c.revision,
            withdrawals,
            events: c.events,
            policy,
        });
        e.set_unused(true);
        e.set_idle(true);
        let elapsed = now.duration_since(settled.since);
        if !quiet && (due || timeout.is_some_and(|limit| elapsed >= limit)) && e.quiet().is_err() {
            // quiet records the loss and schedules its own reconciliation.
            self.settled = None;
        }
    }
}

/// The observation right after a journal commit is not a planned step. It
/// releases an acknowledged tier but keeps a waiter's place (032-353).
fn acknowledged(admission: &mut Admission, now: u64, e: &WorktreeEngine) {
    admission.turn(now).interrupted(e.charged_tiers());
}

/// The engine plans only when ready: no deferred watch batch, reconciliation,
/// pending write, restart, unready state or lost host. A step that returned
/// for one of those knows nothing about demand (032-353). A problem's retry or
/// a merge conflict does: they hold all work, so the place goes.
fn unplanned(c: &squeal_engine::assembly::Control) -> bool {
    !c.ready && c.problem.is_none() && !c.conflict
}

fn quiet_after(policy: &squeal_policy::LoadedPolicy, default: Duration) -> Option<Duration> {
    use squeal_json::Value;
    // Settlement admits only null or a nonnegative safe integer, including 1.0.
    let minutes = match policy
        .policy
        .get("runner")
        .and_then(|r| r.get("hostIdleMinutes"))
    {
        Some(Value::Int(n)) => *n as u64,
        Some(Value::Real(n)) => *n as u64,
        _ => return Some(default),
    };
    (minutes != 0).then(|| Duration::from_secs(minutes * 60))
}

#[test]
fn settled_host_idle_minutes_override_the_service_default() {
    let root = tempfile::tempdir().unwrap();
    let default = Duration::from_secs(120);
    let timeout = || quiet_after(&squeal_policy::load_policy(root.path()), default);
    assert_eq!(timeout(), Some(default));
    for (minutes, expected) in [
        ("null", Some(120)),
        ("0", None),
        ("1.0", Some(60)),
        ("3", Some(180)),
    ] {
        std::fs::write(
            root.path().join("squeal.config.json"),
            format!(r#"{{"runner":{{"hostIdleMinutes":{minutes}}}}}"#),
        )
        .unwrap();
        assert_eq!(timeout(), expected.map(Duration::from_secs));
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
