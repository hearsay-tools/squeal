use super::*;
use squeal_scheduler::{Ask, Grant};
use squeal_watch::Batch;
use squeal_wire::Event;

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
        self.look_at_folders();
        self.planned = false;
        if self.lost_temp() {
            return Ok(now.saturating_add(1_000));
        }
        if now >= self.gate.next && self.pending().is_none() {
            self.watch.request_reconcile();
        }
        let compare = self.compare_installs();
        let kept = self.end_kept();
        let wake = match self.drive(at, grant, &mut event, sample) {
            Ok(next) => next,
            Err(e) => {
                let message = e.to_string();
                self.note_unreadable(&e);
                self.note_repeated(&message);
                self.count_listing_failure();
                self.loss(message.clone());
                for f in self.flights.iter_mut() {
                    if self
                        .outcomes
                        .pending()
                        .is_none_or(|b| b.run.run_id != f.run)
                    {
                        f.lost(&self.hosts, &message);
                    }
                }
                self.problem = Some(message);
                if let Err(e) = self.retire_hosts() {
                    self.loss(format!("retirement: {e}"));
                }
                self.failures = self.failures.saturating_add(1);
                self.retry_discovery()
            }
        };
        Ok(self
            .idle_deadline()
            .filter(|d| *d > now)
            .map_or(wake, |d| wake.min(d))
            .min(self.gap_wake())
            .min(compare)
            .min(kept)
            .min(self.gate.next.max(now.saturating_add(5))))
    }
    /// The worktree's temporary folder was deleted (032-713). A test can fail
    /// for that alone, so no reply counts from here and nothing starts. The
    /// open runs stay open: `handover` owes them to the next engine. A folder
    /// that a runner made at the path again is another one.
    fn lost_temp(&mut self) -> bool {
        let lost = self.temp_deleted();
        if lost {
            self.last_loss = Some("the temporary folder of the runs was deleted".into());
        }
        lost
    }
    pub(super) fn temp_deleted(&self) -> bool {
        crate::folder::deleted(&self.temp)
    }
    fn retry_discovery(&mut self) -> u64 {
        self.close_first();
        self.keying.invalidate();
        self.stands = None;
        self.scan = Scan::default();
        // A failed wake has not answered the request. Keep it through backoff.
        let failed_wake = self.remote().is_some_and(|r| r.wake_failed());
        self.remote.retry_discovery = self.remote().is_some();
        self.state = State::Dirty;
        self.watch.request_reconcile();
        // A new request after a failed wake already has a machine-wide
        // limit. Do not make it wait for the discovery floor as well.
        self.retry_from = if failed_wake {
            self.now
        } else {
            self.now.saturating_add(1_000)
        };
        // A start costs seconds of CPU. The third failure is no accident.
        let longer = self.failures.saturating_sub(2).min(5);
        let delay = (1_000 << longer).min(30_000);
        let early = self.remote().and_then(|r| r.wake_retry_in());
        self.ask_at = u64::MAX;
        self.retry_at = self
            .now
            .saturating_add(early.map_or(delay, |ms| ms.min(delay)));
        self.retry_at
    }
    /// An edit can repair what failed, so it ends a long pause.
    fn wait_for_edit(&mut self) -> u64 {
        if self.now >= self.ask_at {
            // Without a look at the tree. The lane has its own pauses, and a
            // new install closes it (`check_install`).
            if self.has_prospect() || self.gate.moved() {
                self.retry_at = self.now;
                return self.now;
            }
            self.ask_at = self.now.saturating_add(1_000);
        }
        self.join_hints(self.now);
        if self.deferred.as_ref().is_some_and(|b| !b.paths.is_empty()) {
            self.retry_at = self.retry_at.min(self.retry_from);
        }
        self.retry_at
            .min(self.ask_at)
            .min(self.watch.next_wake())
            .max(self.now)
    }
    /// What came since goes into the look that is due already.
    fn join_hints(&mut self, now: u64) {
        if let Some(next) = self.watch.drain(now) {
            let next = match self.deferred.take() {
                Some(old) => old.and(next),
                None => next,
            };
            // Taken in, as in `drive`: `deferred` is owed the look from here.
            self.reconciling &= !next.reconcile;
            self.note_hints(&next);
            self.deferred = Some(next);
            self.seldom.why = Why::Other;
        }
    }
    fn note_hints(&self, batch: &Batch) {
        if let Some(kept) = &self.kept
            && !batch.paths.is_empty()
        {
            kept.edited
                .store(true, std::sync::atomic::Ordering::Release);
        }
    }
    pub(super) fn loss(&mut self, message: String) {
        crate::assembly::whylog::say(format_args!("LOSS {message}"));
        self.last_loss = Some(message);
        self.seldom = Default::default();
        self.restart = true;
        self.stands = None;
        for f in self.flights.iter_mut() {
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
        {
            let flights: Vec<_> = self.flights.iter().map(|f| format!("{:?}{}{}{}{}{}{} [{}]", f.tier.kind, if f.active() {" active"} else {" ended"}, if f.cutting() {" cut"} else {""}, if f.cut_ends_soon(now) {" soon"} else {""}, if f.aside {" aside"} else {""}, if f.bar_all {" barred"} else {""}, if f.owned.is_some() {" owned"} else {""}, f.files.iter().map(|t| t.path.rsplit('/').next().unwrap_or("").trim_end_matches(".test.ts").to_owned()).collect::<Vec<_>>().join(" "))).collect();
            let state = match self.state { State::Dirty => "Dirty", State::Discover => "Discover", State::Fence => "Fence", State::Key => "Key", State::Publish => "Publish", State::Ready => "Ready", State::Quiet => "Quiet" };
            let said = format!("STATE {state} restart {} partial {} first {} closures {} | {}", self.restart, self.inventory.partial, self.first.is_open_now(), self.scan.closures.len() / 100 * 100, flights.join(" ; "));
            thread_local!(static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) });
            LAST.with(|l| if *l.borrow() != said { crate::assembly::whylog::say(format_args!("{said}")); *l.borrow_mut() = said; });
        }
        // Loss needs neither a live JS host nor rediscovery. Settle the flight
        // even if the user's next edit prevents recovery indefinitely.
        if self.pending().is_none()
            && let Some(n) =
                (self.flights.iter()).position(|f| f.lost_or_not_started() || f.given_up)
        {
            self.flights[..=n].rotate_right(1);
            self.finish(at)?;
            return Ok(now);
        }
        self.reap_finished()?;
        if now < self.retry_at {
            return Ok(self.wait_for_edit());
        }
        let more = self.drain(event)?;
        // Before the first listing there may be no index to recognise an
        // env edit. The host checks both sides of config creation itself.
        if !self.restart
            && self
                .hosts
                .iter()
                .any(|h| matches!(h, Host::Js(js) if js.values().restart_host))
        {
            self.interrupt_scan();
            self.restart_hosts();
        }
        // A listing for a run that ended before goes on. Another one that ends
        // meanwhile waits for its own, or no result would ever arrive.
        let listed = self.ended().next().is_some();
        let ended = self.poll_run(event)? && !listed;
        self.check_project_nodes();
        // A listing that ends with it is asked below.
        if self.state != State::Discover {
            self.take_node_over()?;
        }
        self.send_cuts()?;
        let soon = now.saturating_add(5);
        // Continue servicing the native feed during a slow write, but do not
        // observe another pass against the same uncommitted ledger. Whoever writes
        // all the time gives a hint for each step, and only a look for each.
        if self.deferred.is_none() && now >= self.looks.calm {
            self.deferred = self.watch.drain(now);
            // Only a batch can wait. The answer reads the list of mounts.
            self.seldom.why = if self.deferred.is_some() && self.watch.may_wait() {
                Why::Time
            } else if self.watch.is_for_run() {
                Why::Run
            } else {
                Why::Other
            };
            if self.deferred.as_ref().is_some_and(|b| b.reconcile) {
                self.reconciling = false;
            }
            if let Some(batch) = &self.deferred {
                self.note_hints(batch);
            }
        } else if self.deferred.is_some() && self.looks.disturbed() {
            // Also in the pause, since their own wait begins when they are read.
            self.join_hints(now);
        }
        // A second reply during writer retry belongs to the next turn.
        // Its own verification starts only after the front result's exact ack.
        if ended
            && self.outcomes.pending().is_none()
            && !self.can_verify_tier()
            && !self.refills_first()
        {
            // The container replied after cleanup. Keep the edit's fresh
            // listing due, but no result of a barred repeat needs its proof.
            let retire = self.can_record_empty_crash() || self.barred_repeat();
            self.relist_ended();
            if retire {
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
        if (self.held() || self.missing_install().is_some())
            && self
                .flights
                .first()
                .is_some_and(|f| f.bar_all && !f.active())
        {
            self.learn()?;
            self.finish(at)?;
            return Ok(now);
        }
        if now < self.looks.again {
            // The runs are polled meanwhile. Nothing starts on an old look.
            let idle = self.flights.iter().all(|f| f.aside);
            return Ok(if idle { self.looks.again } else { soon });
        }
        if self.watch_check_pending()? {
            return Ok(soon);
        }
        let mut batch = self.deferred.take();
        let why = self.look_for(&mut batch, at);
        let wake = self.watch.next_wake().max(self.looks.calm);
        if let Some(mut batch) = batch {
            // A narrow hint cannot replace the full discovery fence.
            batch.reconcile |= self.state == State::Fence;
            self.look(batch, at, why)?;
            return Ok(now);
        }
        if more {
            return Ok(now);
        }
        let mut wake = wake;
        let edited =
            !self.changed.is_empty() || !self.invalidations.is_empty() || !self.affected.is_empty();
        let runs = self.flights.iter().filter(|f| !f.aside).count();
        let alone = runs == 1 && self.config.hosts.len() == 1;
        let mut busy = false;
        let mut replaced = vec![];
        for f in self.flights.iter_mut().filter(|f| f.active()) {
            let vitest = matches!(
                self.config.hosts[f.part],
                Spec::Js(squeal_wire::HostRunner::Vitest, _)
            );
            let vitest_batch = vitest && f.tier.kind == squeal_scheduler::Kind::Batch;
            // A re-keyed member of a promoted Vitest batch can run at its new
            // key beside the original. Its old key stays barred.
            f.overtaken |= !vitest_batch
                && self.hold.is_none_or(|t| t <= now)
                && f.tier.files.iter().all(|id| {
                    self.affected.contains(id) && (f.barred.contains(id) || !f.env.contains_key(id))
                });
            let may_end = !self.restart
                && self.config.hosts[f.part].at().cut_ends_worker()
                && f.looks_and_ends_soon(&self.scheduler, now);
            if f.bar_all || f.overtaken && !may_end {
                f.cancel(&mut self.hosts, now, self.reg.cut_timeout(), false)?;
            }
            wake = wake
                .min(match f.rings() {
                    _ if f.more => now,
                    true => u64::MAX,
                    false => soon,
                })
                .min(f.tier.deadline.filter(|d| *d > now).unwrap_or(u64::MAX));
            if f.owned.is_some() || self.state == State::Ready {
                // The runner that lists is another one, but the end of this run
                // begins a long listing anew (032-1076). A short one is faster.
                busy |= self.state == State::Dirty
                    && f.cut_ends_soon(now)
                    && self.inventory.is_long(self.reg.whole_listing);
                continue;
            }
            // Discovery beside a run, on the session that runs it, as in the
            // stable: a listing call overlaps a run there. The next hosts
            // cannot replace the session.
            if self.restart {
                busy = true;
                continue;
            }
            // A local Vitest pass that can run for minutes keeps the session
            // it has, through result ack, and the listing gets another
            // (032-354). Its walks are the files', whichever session read them,
            // but for the ones with a glob (`replace_listing`).
            if let (true, Host::Js(fast)) = (vitest, &self.hosts[f.part]) {
                if f.cutting() || alone && !edited && !f.paired_batch {
                    busy = true;
                } else if (edited || f.paired_batch)
                    // One for an edit takes seconds, less than another Vitest needs.
                    && !f.tier.many
                    && matches!(
                        f.tier.kind,
                        squeal_scheduler::Kind::Batch | squeal_scheduler::Kind::Backlog
                    )
                {
                    let listing = self.config.vitest_instance(&self.reg, f.part, fast)?;
                    f.owned = Some(std::mem::replace(&mut self.hosts[f.part], listing));
                    f.detached = true;
                    replaced.push(f.part);
                }
            }
        }
        for part in replaced {
            self.replace_listing(part);
        }
        // The same container thread lists and cleans up. A listing ahead
        // of cleanup would only be thrown away. Keep polling the cut, with
        // the usual bound on waiting for it before starting discovery.
        let cutting = self
            .flights
            .first()
            .is_some_and(|f| f.active() && f.cut_ends_soon(now));
        if busy || cutting && self.barred_repeat() {
            return Ok(wake);
        }
        if self.missing_install().is_some() {
            if self.flights.is_empty() {
                self.retire_hosts()?;
            }
            return Ok(wake);
        }
        if self.held() {
            // `git add` alone can end the hold. Stat this worktree's own
            // index once a second while held, not on every owner turn.
            if self.merge_observed() && now >= self.next_merge_poll {
                self.next_merge_poll = now.saturating_add(1000);
                if self.listing.index_moved() {
                    self.reconcile();
                    return Ok(now);
                }
            }
            return Ok(if self.next_merge_poll > now {
                wake.min(self.next_merge_poll)
            } else {
                wake
            });
        }
        if self.flights.is_empty() {
            if (self.state == State::Dirty || self.tentative_inventory()) && self.remote_gate()? {
                if self.state == State::Dirty {
                    self.poll_dormant();
                }
                return Ok(wake.min(now.saturating_add(100)));
            }
            if self.remote.handle.is_some() {
                self.leave_dormant();
            }
        }
        self.resume_remote()?;
        let timed_gap = self.poll_gaps();
        let permit = self.remote.discovery_permit(timed_gap);
        // Keep the published siblings ready if the sleeping guest says no.
        if timed_gap && permit.is_ok() {
            self.reconcile();
        }
        self.look_again_at_failures();
        if self.walks.unconfirmed.is_under_way() {
            if self.confirm_walks()? {
                return Ok(now);
            }
            if self.walks.unconfirmed.is_asked() {
                wake = wake.min(soon);
            }
        }
        match self.state {
            State::Dirty => {
                let Ok(retry) = permit else {
                    return Ok(wake.min(now.saturating_add(1_000)));
                };
                self.learn()?;
                self.prepare()?;
                if self.state == State::Discover {
                    self.remote.retry_discovery = false;
                    self.scan.retry = retry;
                }
            }
            State::Discover => {
                if self.hosts.len() < self.config.hosts.len() {
                    if !self.retiring.is_empty() {
                        return Ok(wake.min(soon));
                    }
                    let part = self.hosts.len();
                    match self.node_is_known() {
                        Ok(true) => (),
                        Ok(false) => return Ok(wake.min(soon)),
                        Err(e) if self.fail_part(part, &e.to_string()) => return Ok(now),
                        Err(e) => return Err(e),
                    }
                    if self.starts_failed(part) {
                        self.hosts.push(Host::Failed);
                        return Ok(now);
                    }
                    if let Some(Host::Routed(h)) = self.remote.prepared.get(&part) {
                        use std::task::Poll;
                        match h.activate(&self.listing, &self.ledger) {
                            Poll::Pending => return Ok(wake.min(soon)),
                            Poll::Ready(false) => {
                                // One replacement, straight into the active set.
                                let stale = self.remote.prepared.remove(&part).unwrap();
                                self.retire_pass(stale, None)?;
                                return Ok(now);
                            }
                            Poll::Ready(true) => (),
                        }
                    }
                    if let Some(host) = self.remote.prepared.remove(&part) {
                        self.hosts.push(host);
                        return Ok(now);
                    }
                    let host = self.config.start_with(
                        &self.reg,
                        part,
                        Some(&self.remote),
                        self.scan.retry.as_ref(),
                    );
                    match host {
                        Ok(host) => {
                            if let Host::Routed(h) = &host {
                                h.runner.activate_fresh();
                            }
                            self.hosts.push(host);
                        }
                        Err(e) => {
                            if !self.fail_part(part, &e.to_string()) {
                                return Err(e);
                            }
                        }
                    }
                } else if let Some(e) = self.all_failed() {
                    return Err(e);
                } else {
                    let part = self.scan.part();
                    let budget = self.call_budget(part);
                    self.scan.withdrawals = self.withdrawals;
                    self.scan.first = self.inventory.lanes.clone();
                    let polled = self.scan.poll(
                        &mut self.hosts,
                        &self.invalidations,
                        self.kit.as_deref_mut().and_then(kit::KitTrace::pending),
                        &self.config,
                        (&mut self.remote, &mut self.walks),
                        budget,
                    );
                    if self.take_node_over()? {
                        return Ok(now);
                    }
                    let polled = match polled {
                        Ok(polled) => polled,
                        Err(e) => {
                            if self.fail_part(self.scan.part(), &e.to_string()) {
                                return Ok(now);
                            }
                            return Err(io::Error::other(e));
                        }
                    };
                    self.remarks.append(&mut self.scan.remarks);
                    match polled {
                        scan::Poll::NotPlanned(error) => {
                            self.record_unplanned(part, &error.to_string());
                            // The adapter answered. Retiring it would discard the lane's
                            // reconnect deadline and wake the same guest on every poll.
                            if self.restart {
                                return Err(io::Error::other(error));
                            }
                            // Finish listing the others. Only runs of this part
                            // lost their proof; its adapter owns the retry.
                            if self.hosts.iter().enumerate().any(|(i, h)| {
                                !matches!(h, Host::Failed) && (i > part || !self.is_failed(i))
                            }) {
                                for f in self
                                    .flights
                                    .iter_mut()
                                    .filter(|f| f.part == part && !f.active())
                                {
                                    f.lost(&self.hosts, &error.to_string());
                                }
                                self.scan.skip_unplanned();
                                return Ok(now);
                            }
                            self.count_listing_failure();
                            // Nothing can judge a run that has ended. Another
                            // lane's open run goes on, and this lane's own
                            // answers for itself (032-551).
                            for f in self.flights.iter_mut().filter(|f| !f.active()) {
                                f.lost(&self.hosts, &error.to_string());
                            }
                            self.last_loss = Some(error.to_string());
                            self.problem = Some(error.to_string());
                            // The machine answers no sooner for a look here
                            // each second (032-1282).
                            self.failures = self.failures.saturating_add(1);
                            self.retry_discovery();
                            self.ask_at = now.saturating_add(1_000);
                            if !self.flights.is_empty() {
                                // Nobody polls a run during the pause.
                                self.retry_at = self.retry_at.min(self.ask_at);
                            }
                            return Ok(self.retry_at.min(self.ask_at));
                        }
                        scan::Poll::Progressed => {
                            self.note_new_tests();
                            if self.scan.part() > part
                                && let Some(gap) = self.gaps.get_mut(&part)
                                && gap.unplanned
                            {
                                gap.recovering = true;
                            }
                            return Ok(now);
                        }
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
                            self.scan.retry = None;
                            self.remote.listing = None;
                            self.node_lists();
                            if !self.scanned_first() {
                                return Ok(now);
                            }
                            self.invalidations.clear();
                            self.state = State::Fence;
                        }
                    }
                }
            }
            State::Fence => {
                // Always close the discovery window, even when no native hint arrived.
                if self.foresee()? {
                    return Ok(now);
                }
                // What began the listing had a look of its own.
                let batch = Batch {
                    reconcile: true,
                    paths: vec![],
                    lost: None,
                };
                self.look(batch, at, Why::Run)?;
            }
            State::Key => self.key()?,
            State::Publish => unreachable!("waiting for inventory ack"),
            State::Ready if self.first_has_ended() => {
                if self.start_before_saving(at, grant, sample)? {
                    return Ok(now);
                }
                if self.awaits_walks() {
                    return Ok(wake.min(soon));
                }
                if self.is_proven() {
                    self.finish_after(at, true)?;
                    return Ok(now);
                }
                // A full discovery leaves its scan for complete(). An unchanged
                // local run has only the published index, never a new scan.
                if self.scan.parts.is_empty() {
                    if self.gathers() {
                        return Ok(wake.min(soon));
                    }
                    if !self.can_verify_tier() && self.refills_first() {
                        self.relist_ended();
                    } else if !self.verify_tier(at)? {
                        return Ok(wake.min(soon));
                    }
                    return Ok(now);
                }
                if self.flights.first().is_some_and(|f| !f.covered) {
                    self.relist_ended();
                    return Ok(now);
                }
                if !self.producer_ready()? {
                    return Ok(wake.min(soon));
                }
                self.complete(at)?;
            }
            State::Ready | State::Quiet => {
                let wake = self.schedule(wake, grant, at, sample)?;
                self.listed.offer();
                if self.inventory.partial && self.flights.iter().all(|f| f.aside) {
                    self.close_first();
                    return Ok(now);
                }
                return Ok(wake);
            }
        }
        Ok(now)
    }
    /// A call that replaces a session's instance waits for the runs on it
    /// (`Gate.exclusive`), so it may take as long as they may.
    pub(super) fn call_budget(&self, part: usize) -> Duration {
        let shared = |f: &&Flight| f.part == part && f.owned.is_none() && f.active();
        let left = self.flights.iter().filter(shared).map(|f| {
            f.tier
                .deadline
                .map_or(3_600_000, |at| at.saturating_sub(self.now))
        });
        self.reg.call_timeout + Duration::from_millis(left.max().unwrap_or(0))
    }
    /// A run ended that the publication cannot judge: list again for it.
    fn relist_ended(&mut self) {
        self.gather.begins();
        crate::assembly::whylog::say(format_args!("RELIST for a run that ended"));
        if self.can_regrow_routed() {
            self.regrow();
        } else {
            self.relist_run();
            self.state = State::Dirty;
            self.watch.look_after_run();
        }
    }
    fn prepare(&mut self) -> io::Result<()> {
        self.listed.begin(!self.regrown);
        // A parked session has not seen the next listing's invalidations.
        self.close_beside()?;
        let next = self
            .config
            .reload(&self.reg)
            .map_err(|e| self.no_runner(e))?;
        let (nodes, bad) = next.project_nodes();
        let reload = !self.config.same_settings(&next);
        if reload && self.flights.iter().any(Flight::active) {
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
            self.scheduler
                .take_back(std::mem::take(&mut self.first.queue));
            self.keep_second_looks(|_| true);
            let waits = self.scheduler.queued().chain(self.scheduler.resting());
            let runs = self.flights.iter().flat_map(|f| &f.tier.files);
            for id in waits.map(|w| w.id).chain(runs.copied()) {
                self.reschedule.insert(id, self.scheduler.origin(id));
            }
            let mut scheduler = next.scheduler().map_err(|e| self.no_runner(e))?;
            scheduler.number_after(&self.scheduler);
            self.slots.waits.clear();
            self.scheduler = scheduler;
            self.note_names();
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
            if self.flights.iter().any(|f| f.active() && f.owned.is_none()) {
                return Ok(());
            }
            self.first.again();
            self.close_first();
            self.retire_hosts()?;
            self.invalidations.clear();
            self.restart = false;
        }
        if self.hosts.is_empty() {
            self.note_folders();
        }
        if let Some(edit) = self.kit.as_deref_mut().and_then(kit::KitTrace::pending) {
            edit.include(&mut self.invalidations);
        }
        // An eager lane has started before this, and was noted then.
        let eager = self.began.is_some() && !self.remote.prepared.is_empty();
        if self.hosts.is_empty() && self.inventory.index.is_none() && !eager {
            self.note_began();
        }
        self.begin_scan();
        self.begin_first();
        self.state = State::Discover;
        Ok(())
    }
}
