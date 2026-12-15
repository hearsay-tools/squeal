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
        mut event: impl FnMut(Event),
    ) -> io::Result<u64> {
        if now < self.now {
            return Err(io::Error::other("engine monotonic clock went backwards"));
        }
        self.now = now;
        let wake = match self.drive(at, grant, &mut event) {
            Ok(next) => next,
            Err(e) => {
                let message = e.to_string();
                self.loss(message.clone());
                self.problem = Some(message);
                self.keying.invalidate();
                if let Err(e) = self.retire_hosts() {
                    self.loss(format!("retirement: {e}"));
                }
                self.scan = Scan::default();
                if let Some(f) = &mut self.flight {
                    f.lost();
                }
                self.state = State::Dirty;
                self.watch.request_reconcile();
                self.retry_at = now.saturating_add(1000);
                self.retry_at
            }
        };
        Ok(self
            .idle_deadline()
            .filter(|d| *d > now)
            .map_or(wake, |d| wake.min(d)))
    }
    pub(super) fn loss(&mut self, message: String) {
        self.last_loss = Some(message);
        self.restart = true;
        if let Some(f) = &mut self.flight {
            f.bar_all = true;
        }
    }
    fn drive(
        &mut self,
        at: i64,
        grant: impl FnMut(Ask) -> Option<Grant>,
        event: &mut impl FnMut(Event),
    ) -> io::Result<u64> {
        let now = self.now;
        // Loss needs neither a live JS host nor rediscovery. Settle the flight
        // even if the user's next edit prevents recovery indefinitely.
        if self.pending().is_none() && self.flight.as_ref().is_some_and(Flight::without_report) {
            self.finish(at)?;
            return Ok(now);
        }
        self.reap_finished()?;
        if now < self.retry_at {
            return Ok(self.retry_at);
        }
        let more = self.drain(event)?;
        self.poll_run()?;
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
        if self.quiet_check_pending()? {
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
        if let Some(f) = &mut self.flight
            && f.active()
        {
            if f.bar_all
                || (self.hold.is_none_or(|t| t <= now)
                    && f.tier.files.iter().all(|id| self.affected.contains(id)))
            {
                f.cancel(&mut self.hosts, now, self.reg.close_timeout, false)?;
            }
            if more {
                return Ok(now);
            }
            return Ok(soon
                .min(wake)
                .min(f.tier.deadline.filter(|d| *d > now).unwrap_or(u64::MAX)));
        }
        if more {
            return Ok(now);
        }
        if self.held() {
            return Ok(wake);
        }
        if self.flight.is_none() {
            if self.state == State::Dirty && self.remote_gate()? {
                return Ok(wake.min(now.saturating_add(100)));
            }
            self.resume_remote()?;
        }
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
                    let host = match self.remote.prepared.remove(&part) {
                        Some(host) => host,
                        None => self.config.start(&self.reg, part, Some(&self.remote))?,
                    };
                    self.hosts.push(host);
                } else if self
                    .scan
                    .poll(
                        &mut self.hosts,
                        &self.invalidations,
                        &self.config,
                        &self.remote,
                        self.reg.call_timeout,
                    )
                    .map_err(io::Error::other)?
                {
                    self.remote.listing.lock().unwrap().take();
                    self.invalidations.clear();
                    self.state = State::Fence;
                } else {
                    return Ok(wake.min(soon));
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
            State::Ready if self.flight.is_some() => {
                if !self.producer_ready()? {
                    return Ok(wake.min(soon));
                }
                self.complete(at)?;
            }
            State::Ready | State::Quiet => {
                // No existing flight reaches admission. Stamp this turn's launch
                // even if sending the call failed after registering the run.
                let next = self.schedule(wake, grant);
                if let Some(f) = &mut self.flight {
                    f.started_at = Some(at);
                }
                return next;
            }
        }
        Ok(now)
    }
    fn prepare(&mut self) -> io::Result<()> {
        let next = Config::read(&self.reg)?;
        let nodes = next.project_nodes()?;
        let reload = !self.config.same_settings(&next);
        if reload {
            self.remote.prepared.clear();
            if next.loaded.policy.get("remote").unwrap()["allowed"] == Value::Bool(false)
                && let Some(remote) = self.remote.handle.take()
            {
                remote.begin_exit();
                remote.release().map_err(io::Error::other)?;
            }
            self.reschedule
                .extend(self.scheduler.queued().map(|w| w.id));
            if let Some(f) = &self.flight {
                self.reschedule.extend(&f.tier.files);
            }
            self.scheduler = next.scheduler()?;
            self.scheduler.set_idle(self.idle_since.is_some());
            self.scheduler.hold_until(self.hold);
            self.scheduler.note_revision(self.now);
            self.config = next;
            self.set_load_per_cpu(self.load_per_cpu)?;
        }
        if reload || nodes != self.project_nodes {
            self.project_nodes = nodes;
            self.invalidate_hosts();
        }
        if self.restart {
            self.retire_hosts()?;
            self.invalidations.clear();
            self.restart = false;
        }
        self.scan = Scan::default();
        self.state = State::Discover;
        Ok(())
    }
    fn refresh(&mut self) -> io::Result<Option<Index>> {
        if self.hosts.is_empty() {
            return Err(io::Error::other("no runner host"));
        }
        if self.hosts.iter().any(|h| h.omitted() != 0) {
            return Err(io::Error::other("host omitted test files"));
        }
        let observation = Observation {
            policy: &self.config.loaded.policy,
            producers: &self.scan.producers,
            environments: &self.scan.environments,
            closures: &self.scan.closures,
        };
        self.keying
            .refresh(&mut self.ledger, &mut self.listing, &observation)
    }
    fn key(&mut self) -> io::Result<()> {
        if let Some(index) = self.refresh()? {
            if !self.check_project_nodes() {
                return Ok(());
            }
            self.publishing =
                Some(
                    self.inventory
                        .replace(&self.scan, index, &mut self.ledger, &self.config)?,
                );
            if self.flight.is_none() {
                self.scan = Scan::default();
            }
            self.state = State::Publish;
            self.submit()?;
        } else {
            self.watch.request_reconcile();
        }
        Ok(())
    }
    /// A writer ack may have taken arbitrarily long. Do not spend the discovery
    /// fence twice. Recheck even directory-only and non-git install inputs here.
    fn complete(&mut self, at: i64) -> io::Result<()> {
        if self.completion_moved(at)? {
            return Ok(());
        }
        let config = Config::read(&self.reg)?;
        if !self.config.same_settings(&config) {
            self.invalidate_hosts();
            return Ok(());
        }
        let Some(index) = self.refresh()? else {
            self.state = State::Dirty;
            self.watch.request_reconcile();
            return Ok(());
        };
        let old = self.inventory.index.as_ref().unwrap();
        if index.rows().len() != old.rows().len()
            || index.projects.iter().any(|(name, project)| {
                old.projects.get(name).is_none_or(|p| {
                    p.installed != project.installed || p.environment != project.environment
                })
            })
            || self.inventory.files(&self.ledger).any(|(id, f)| {
                self.scan.incomplete.get(&f).map(String::as_str) != self.inventory.incomplete(id)
                    || index
                        .get(&self.ledger, &f)
                        .is_none_or(|k| k.key != self.inventory.key(&self.ledger, &f))
            })
        {
            self.invalidate_hosts();
            return Ok(());
        }
        if !self.check_project_nodes() {
            return Ok(());
        }
        self.inventory.admissions = std::mem::take(&mut self.scan.admissions);
        self.inventory.index = Some(index);
        self.scan = Scan::default();
        self.finish(at)
    }
}
