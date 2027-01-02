//! Quiet retains the last inventory, never a dispatchable selection. The
//! scheduler still owns eligibility; a synthetic start spends no capacity.
use super::*;
use crate::install::DiskInstall;
use squeal_keys::packages::Fingerprints;
use squeal_scheduler::{Ask, End, Grant, Kind, Step};

/// How long a refused ask stands while other tiers run and are polled.
const DENIED_MS: u64 = 25;

impl WorktreeEngine {
    /// Is no agent of the worktree in a turn? The moment of a group at `pause`
    /// or `stop`. None: not known, a group that has files then asks for it.
    pub fn set_paused(&mut self, paused: Option<bool>) {
        self.planner_wake = None;
        self.scheduler.set_idle(paused);
    }
    pub fn asks_paused(&self) -> bool {
        self.scheduler.asks_idle()
    }
    /// Has this worktree nothing to do? Only its exit counts from here.
    pub fn set_idle(&mut self, idle: bool) {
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

    /// Each lane's waits for quiet (`Scheduler::quiet_ends`, 032-1414).
    pub fn quiet_ends(
        &self,
        now: u64,
    ) -> impl Iterator<Item = (squeal_scheduler::Lane, bool, u64)> {
        self.scheduler.quiet_ends(now)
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
        // between its inventory ack and dispatch. Nor before the answer to a
        // group that asks whether an agent works.
        if !self.walks.unconfirmed.is_empty() || self.runnable() || self.asks_paused() {
            return Ok(false);
        }
        // Retiring the hosts also drops the live key token. A sleeping
        // peer's hook may compare only a listing that still had it here.
        self.inventory.quiet_omitted = self
            .inventory
            .index
            .as_ref()
            .filter(|i| i.fresh(&self.ledger))
            .and_then(|_| self.status_view().omitted());
        self.rest_later();
        self.keying.invalidate();
        self.state = State::Quiet;
        self.rest_numbers.clear();
        // A machine's local host may have ended long ago.
        let node = (self.hosts.iter()).find_map(|h| executable::running(h.pid()));
        self.program = node.or(self.program.take());
        self.keep_walks_for_others();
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
    fn plan(&mut self, synthetic: bool, mut grant: impl FnMut(Ask) -> Option<Grant>) -> Step {
        if let Some(at) = self.planner_wake
            && at > self.now
        {
            return Step::Idle(Some(at));
        }
        self.refresh_routes();
        (self.asking, self.planned) = (false, true);
        let mut asked = false;
        let ask = |ask| {
            asked = true;
            grant(ask)
        };
        let step = if synthetic {
            self.scheduler.step(self.now, ask)
        } else {
            self.plan_with_slots(ask)
        };
        self.planner_wake = match step {
            Step::Idle(next) if !asked => Some(next.unwrap_or(u64::MAX)),
            _ => None,
        };
        step
    }

    /// The last step made no plan, and the one before was refused. It asked
    /// for nothing, but the earlier request holds: without this, the host
    /// would drop it before it can answer (032-602).
    pub fn kept_ask(&self) -> bool {
        self.asking && !self.planned
    }

    /// The pool has an answer to the refused request: plan at the next step.
    pub fn pool_answered(&mut self) {
        if self.asking {
            self.planner_wake = None;
        }
    }

    fn runnable(&mut self) -> bool {
        match self.plan(true, |ask| Some(Grant::local(ask.want))) {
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
        grant: impl FnMut(Ask) -> Option<Grant>,
        at: i64,
        sample: impl FnOnce() -> Option<f64>,
    ) -> io::Result<u64> {
        if self.stopping {
            return Ok(wake);
        }
        let wake = wake.min(self.fence_groups());
        if self.state == State::Quiet {
            if self.runnable() {
                self.reconcile();
                return Ok(self.now);
            }
            return Ok(wake.min(self.planner_wake.unwrap_or(wake)));
        }
        // Two runs of a file must not be at work at once (032-1322).
        if self.retiring.iter().any(|w| w.runs) {
            return Ok(wake.min(self.now.saturating_add(5)));
        }
        let next = if self.flights.iter().all(|f| f.aside) {
            self.plan(false, grant)
        } else if let Some(next) = self.plan_beside(grant) {
            next
        } else {
            return Ok(wake);
        };
        let waits: Vec<_> = self.scheduler.queued().map(|w| (self.ledger.paths().resolve(PathId::at(w.id.path as usize).unwrap()).map(|p| String::from_utf8_lossy(p).into_owned()), self.scheduler.origin(w.id))).collect();
        let said = format!("PLAN {} queued {} {:?} partial {} flights {}", match &next { Step::Idle(at) => format!("idle {at:?}"), _ => "starts".into() }, waits.len(), &waits[..waits.len().min(8)], self.inventory.partial, self.flights.len());
        thread_local!(static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) });
        LAST.with(|l| if *l.borrow() != said { crate::assembly::whylog::say(format_args!("{said} now {}", self.now)); *l.borrow_mut() = said; });
        self.follow(next, wake, at, sample)
    }

    /// A slot whose run has ended while files can start: they do so before
    /// the listing and the save that this run needs (`start_before_saving`).
    pub(super) fn refills_first(&self) -> bool {
        self.state == State::Ready
            && !self.can_record_empty_crash()
            && (self.flights.first())
                .is_some_and(|f| !f.active() && self.scheduler.in_slot(f.tier.id))
    }

    /// Several slots can have ended, and each result is saved on its own.
    /// Neither an edit nor the next waiting files wait for that (032-602).
    pub(super) fn start_before_saving(
        &mut self,
        at: i64,
        grant: impl FnMut(Ask) -> Option<Grant>,
        sample: impl FnOnce() -> Option<f64>,
    ) -> io::Result<bool> {
        let slot = self.flights.first().map(|f| f.tier.id);
        let in_slot = slot.is_some_and(|id| self.scheduler.in_slot(id));
        if self.stopping || !in_slot || self.is_full() || self.saves_first() {
            return Ok(false);
        }
        self.fence_groups();
        match self.plan_beside(grant) {
            None | Some(Step::Idle(_)) => Ok(false),
            Some(next) => self.follow(next, self.now, at, sample).map(|_| true),
        }
    }

    fn follow(
        &mut self,
        next: Step,
        wake: u64,
        at: i64,
        sample: impl FnOnce() -> Option<f64>,
    ) -> io::Result<u64> {
        match next {
            Step::Start(tier) => {
                let id = tier.id;
                if tier.kind == Kind::Slow {
                    // One pause starts one run: a prompt may have come since.
                    self.scheduler.set_idle(None);
                }
                if let Err(e) = self.launch(tier, at, sample) {
                    // Paired sends that fail after slot installation settle
                    // through launch's terminal write, not this rollback.
                    self.scheduler.finish(id, End::NotStarted, []);
                    if !self.flights.is_empty() && self.flights.iter().all(|f| f.tier.id != id) {
                        self.reconcile();
                        self.last_loss = Some(format!("beside launch: {e}"));
                        self.planner_wake = Some(self.now.saturating_add(1000));
                        return Ok(wake);
                    }
                    return Err(e);
                }
                Ok(self.now)
            }
            Step::Idle(next) => Ok(next.map_or(wake, |n| n.min(wake))),
            Step::Cancel(id, reason) => {
                self.yield_tier(id, reason)?;
                Ok(self.now)
            }
        }
    }

    /// The next move while other tiers run: a tier in a free lane or slot, one
    /// beside a batch or a hung tier, or a cut. None: nothing to decide now.
    fn plan_beside(&mut self, mut grant: impl FnMut(Ask) -> Option<Grant>) -> Option<Step> {
        // A run that has answered and is being proven cannot be cut any more,
        // so the scheduler decides nothing about it in those few milliseconds.
        let proving = |f: &Flight| f.active() && !f.cuttable() && !f.cutting();
        // Avoid a queue walk on every 5 ms poll. New inventory, a wait,
        // or either result ack invalidates the cached admission decision.
        if self.planner_wake.is_some_and(|at| at > self.now) || self.flights.iter().any(proving) {
            return None;
        }
        self.refresh_routes();
        self.planned = true;
        let mut denied = false;
        let mut ask = |ask| {
            let offer = grant(ask);
            denied |= offer.is_none_or(|g| g.wait);
            offer
        };
        let earlier = |a: Option<u64>, b: Option<u64>| a.into_iter().chain(b).min();
        let mut next = self.plan_with_slots(&mut ask);
        if let Step::Idle(wake) = next {
            next = match self.scheduler.start_beside(self.now, &mut ask) {
                Step::Idle(at) => Step::Idle(earlier(wake, at)),
                step => step,
            };
        }
        let edits = self.flights.iter().filter(|f| f.beside_batch());
        let edits: Vec<_> = edits.map(|f| (f.sequence, f.tier.id)).collect();
        for (sequence, id) in edits {
            let Step::Idle(wake) = next else { break };
            if self.is_current(sequence) {
                let step = self
                    .scheduler
                    .start_batch_while_beside(self.now, id, &mut ask);
                next = match step {
                    Step::Idle(at) => Step::Idle(earlier(wake, at)),
                    step => step,
                };
            }
        }
        if let Step::Idle(wake) = next {
            // A new offer can arrive long before the scheduler's own retry.
            let soon = denied.then(|| self.now.saturating_add(DENIED_MS));
            self.planner_wake = Some(earlier(wake, soon).unwrap_or(u64::MAX));
        }
        self.asking = denied && matches!(next, Step::Idle(_));
        Some(next)
    }

    /// Cut a tier for the work that waits for it (011 C4). Only a runner that
    /// can cancel gets here.
    pub(super) fn yield_tier(
        &mut self,
        id: squeal_scheduler::RunId,
        reason: squeal_scheduler::Cancel,
    ) -> io::Result<()> {
        use squeal_scheduler::Cancel;
        let cause = match reason {
            Cancel::Superseded => CancelCause::Supersession,
            Cancel::Backlog => CancelCause::Backlog,
            Cancel::Yield => CancelCause::Yield,
            // The run's own deadline stops it (`Flight::advance`).
            Cancel::Timeout => return Ok(()),
        };
        let (now, budget) = (self.now, self.reg.grace(cause));
        let Some(f) = self.flights.iter_mut().find(|f| f.tier.id == id) else {
            return Ok(());
        };
        f.cut(&mut self.hosts, now, budget, cause)
    }

    // Git and exact paths alone cannot see e.g. an ignored install patch.
    // Compare fresh disk fingerprints only to decide whether to wake. Never
    // synthesize new keys from a closed host's environment or closures.
    pub(super) fn environment_moved(&self) -> io::Result<bool> {
        Ok(self.settings_moved() || !self.installs(None)?.stand)
    }

    /// Settings that no longer load have moved too. Discovery reads them
    /// again and records why no runner is left (003-52).
    pub(super) fn settings_moved(&self) -> bool {
        !self
            .config
            .reload(&self.reg)
            .is_ok_and(|next| self.config.same_settings(&next))
    }

    /// Reads what each project has installed now, and compares it with what its
    /// keys were made with. For decisions of this moment only: a later one reads
    /// again, or a change between them is lost. `held`: as if the linked folders
    /// of the keys still held what they did then.
    pub(super) fn installs(&self, held: Option<&Index>) -> io::Result<Packages> {
        let index = self.inventory.index.as_ref().unwrap();
        let mut fingerprints = Fingerprints::default();
        let mut now = Packages {
            stand: (index.projects.values()).all(|p| p.outside_stands(&self.listing)),
            folders: BTreeMap::new(),
        };
        for (project, root) in &self.inventory.install_roots {
            let name = match root {
                Some(id) => {
                    str::from_utf8(self.ledger.paths().require(*id)?).map_err(io::Error::other)?
                }
                None => "",
            };
            let mut source = DiskInstall::new(self.reg.env.root())?;
            if let Some(index) = held {
                source = source.held(&index.projects[project].folders);
            }
            let installed = fingerprints.of(&source, name)?;
            let then = &index.projects[project];
            now.stand &= installed == then.installed;
            now.folders.extend(source.folders().moved(&then.folders));
            source.finish()?;
        }
        Ok(now)
    }
}

/// The packages at one moment, beside those that the keys were made with.
pub(super) struct Packages {
    /// They are the same.
    pub stand: bool,
    /// The linked folders that moved, with the file that changed last in each.
    pub folders: BTreeMap<String, String>,
}
