//! Quiet retains the last inventory, never a dispatchable selection. The
//! scheduler still owns eligibility; a synthetic start spends no capacity.
use super::*;
use crate::install::DiskInstall;
use squeal_keys::packages::Fingerprints;
use squeal_scheduler::{Ask, End, Grant, Step};

impl WorktreeEngine {
    pub fn set_idle(&mut self, idle: bool) {
        if self.idle_since.is_some() != idle {
            self.planner_wake = None;
        }
        self.scheduler.set_idle(idle);
        if idle {
            self.idle_since.get_or_insert(self.now);
        } else {
            self.idle_since = None;
        }
    }
    pub fn set_unused(&mut self, unused: bool) {
        if unused {
            self.unused_since.get_or_insert(self.now);
        } else {
            self.unused_since = None;
        }
    }
    pub(super) fn idle_deadline(&self) -> Option<u64> {
        if self.idle_since.is_none() && self.unused_since.is_none() {
            return None;
        }
        let (idle, unused) = self.config.exits;
        [(self.idle_since, idle), (self.unused_since, unused)]
            .into_iter()
            .filter_map(|(since, minutes)| {
                Some(since?.saturating_add((minutes * 60_000.).ceil() as u64))
            })
            .min()
    }
    /// The catch-up this worktree's waits for quiet hold in their last 30 s
    /// and when that count next changes (`Scheduler::quiet_demand`, 032-382).
    /// Read from the scheduler, so neither a cached planner sleep nor a
    /// closed idle host hides it: a closed host keeps its waits and reopens
    /// when one ends.
    pub fn quiet_demand(&self, now: u64) -> (usize, Option<u64>) {
        self.scheduler.quiet_demand(now)
    }

    /// Close only settled hosts. False means busy or not ready. Idempotent.
    /// Keep stepping on absolute wakes, including while a write is pending.
    pub fn quiet(&mut self) -> io::Result<bool> {
        let c = self.control();
        if !c.ready || c.running {
            return Ok(false);
        }
        if c.quiet {
            return Ok(true);
        }
        // A still-expired idle timer must not close a freshly woken host
        // between its inventory ack and dispatch.
        if self.runnable() {
            return Ok(false);
        }
        self.keying.invalidate();
        self.state = State::Quiet;
        // The next hosts go on from these walks (032-550).
        let mut cache = std::mem::take(&mut self.cache);
        cache.values_mut().for_each(scan::Part::pack);
        let retired = self.retire_hosts();
        self.cache = cache;
        retired?;
        Ok(true)
    }

    // Remember genuine scheduler sleeps across watch polls. Never cache a
    // capacity denial: a new external offer can arrive before the retry.
    fn plan(&mut self, mut grant: impl FnMut(Ask) -> Option<Grant>) -> Step {
        if let Some(at) = self.planner_wake
            && at > self.now
        {
            return Step::Idle(Some(at));
        }
        self.refresh_routes();
        let mut asked = false;
        let step = self.scheduler.step(self.now, |ask| {
            asked = true;
            grant(ask)
        });
        self.planner_wake = match step {
            Step::Idle(next) if !asked => Some(next.unwrap_or(u64::MAX)),
            _ => None,
        };
        step
    }

    fn runnable(&mut self) -> bool {
        match self.plan(|ask| Some(Grant::local(ask.want))) {
            Step::Start(tier) => {
                self.scheduler.finish(tier.id, End::NotStarted, []);
                true
            }
            Step::Idle(_) => false,
            Step::Cancel(..) => unreachable!("no flight while quiet"),
        }
    }

    pub(super) fn schedule(
        &mut self,
        wake: u64,
        mut grant: impl FnMut(Ask) -> Option<Grant>,
        at: i64,
        sample: impl FnOnce() -> Option<f64>,
    ) -> io::Result<u64> {
        if self.state == State::Quiet {
            if self.runnable() {
                self.reconcile();
                return Ok(self.now);
            }
            return Ok(wake.min(self.planner_wake.unwrap_or(wake)));
        }
        let mut denied = false;
        let next = if let Some(f) = self.flights.first() {
            if f.bar_all
                || f.cutting()
                || self.flights.len() > 1
                || self.planner_wake.is_some_and(|at| at > self.now)
            {
                return Ok(wake);
            }
            // Avoid a queue walk on every 5 ms poll. New inventory, a wait,
            // or either result ack invalidates the cached admission decision.
            if f.beside {
                if !f.beside_batch() || !self.current_flights() {
                    return Ok(wake);
                }
                self.scheduler
                    .start_batch_while_beside(self.now, f.tier.id, |ask| {
                        let offer = grant(ask);
                        denied |= offer.is_none();
                        offer
                    })
            } else {
                match self.scheduler.start_beside(self.now) {
                    Step::Idle(next) => {
                        let held = self.hold.filter(|t| *t > self.now);
                        self.planner_wake = Some(held.or(next).unwrap_or(u64::MAX));
                        return Ok(wake);
                    }
                    step => step,
                }
            }
        } else {
            self.plan(grant)
        };
        match next {
            Step::Start(tier) => {
                let id = tier.id;
                if let Err(e) = self.launch(tier, at, sample) {
                    // Paired sends that fail after slot installation settle
                    // through launch's terminal write, not this rollback.
                    self.scheduler.finish(id, End::NotStarted, []);
                    if self.flights.len() == 1
                        && self.flights.first().is_some_and(|f| f.tier.id != id)
                    {
                        self.reconcile();
                        self.last_loss = Some(format!("beside launch: {e}"));
                        self.planner_wake = Some(self.now.saturating_add(1000));
                        return Ok(wake);
                    }
                    return Err(e);
                }
                Ok(self.now)
            }
            Step::Idle(next) => {
                if !self.flights.is_empty() && !denied {
                    self.planner_wake = Some(next.unwrap_or(u64::MAX));
                }
                Ok(next.map_or(wake, |n| n.min(wake)))
            }
            Step::Cancel(..) => unreachable!("only step when no flight owns the host"),
        }
    }

    // Git and exact paths alone cannot see e.g. an ignored install patch.
    // Compare fresh disk fingerprints only to decide whether to wake. Never
    // synthesize new keys from a closed host's environment or closures.
    pub(super) fn environment_moved(&self) -> io::Result<bool> {
        // Settings that no longer load have moved too. Discovery reads them
        // again and records why no runner is left (003-52).
        if !Config::read(&self.reg).is_ok_and(|next| self.config.same_settings(&next)) {
            return Ok(true);
        }
        let index = self.inventory.index.as_ref().unwrap();
        let mut fingerprints = Fingerprints::default();
        for (project, root) in &self.inventory.install_roots {
            let name = match root {
                Some(id) => {
                    str::from_utf8(self.ledger.paths().require(*id)?).map_err(io::Error::other)?
                }
                None => "",
            };
            let source = DiskInstall::new(self.reg.env.root())?;
            let installed = fingerprints.of(&source, name)?;
            source.finish()?;
            if installed != index.projects[project].installed {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
