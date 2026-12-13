use super::*;

/// Last observation for an owner loop. No per-file walk, history copy or I/O.
#[derive(Clone, Copy, Debug)]
pub struct Control<'a> {
    pub revision: i64,
    /// A named request can use this inventory. Not a currentness claim.
    pub ready: bool,
    pub problem: Option<&'a str>,
    pub last_loss: Option<&'a str>,
    pub running: bool,
    pub executing: bool,
    pub pending: bool,
    pub hold_until: Option<u64>,
    pub conflict: bool,
    pub files: usize,
    pub hosts: usize,
    pub events: u64,
    pub idle_due: bool,
    pub quiet: bool,
}
#[derive(Debug)]
pub struct Status {
    pub revision: i64,
    pub ready: bool,
    pub problem: Option<String>,
    pub last_loss: Option<String>,
    /// Includes a terminal report still awaiting verification or acknowledgement.
    pub running: bool,
    pub executing: bool,
    pub hold_until: Option<u64>,
    pub conflict: bool,
    pub files: Vec<FileStatus>,
    pub hosts: Vec<i64>,
    pub events: u64,
    pub idle_due: bool,
}
#[derive(Debug)]
pub struct FileStatus {
    pub file: TestFileRef,
    pub key: String,
    /// Evidence at this key, not necessarily passing evidence.
    pub current: bool,
    pub known: Option<Known>,
    pub phase: Option<Phase>,
}

impl WorktreeEngine {
    /// Pause admission and preemption, not observation, control or runner deadlines.
    pub fn hold_until(&mut self, until: Option<u64>) {
        if self.hold != until {
            self.planner_wake = None;
        }
        self.hold = until;
        self.scheduler.hold_until(until);
    }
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
    /// A caller measurement, never process state read from inside this registration.
    pub fn set_load_per_cpu(&mut self, load: f64) -> io::Result<()> {
        if !load.is_finite() || load < 0. {
            return Err(io::Error::other("invalid load per CPU"));
        }
        let previous = self.load_per_cpu;
        self.load_per_cpu = load;
        for (id, g) in self.config.facts.groups().iter().enumerate() {
            let limits = self.config.limits(id);
            let guard = if g.name == "slow" {
                Some(limits)
            } else {
                limits.get("deferUnderLoad")
            };
            if let Some(guard) = guard {
                let bound = match guard["maxLoadPerCpu"] {
                    Value::Int(n) => n as f64,
                    Value::Real(n) => n,
                    _ => 1.,
                };
                if (previous > bound) != (load > bound) {
                    self.planner_wake = None;
                }
                self.scheduler.set_overloaded(slot(id)?, load > bound);
            }
        }
        Ok(())
    }
    pub fn active_tier(&self) -> Option<&squeal_scheduler::Tier> {
        self.flight.as_ref().map(|f| &f.tier)
    }
    pub fn control(&self) -> Control<'_> {
        let pending = self.pending().is_some();
        let ready = self.problem.is_none()
            && !pending
            && self.deferred.is_none()
            && !self.reconciling
            && !self.restart
            && matches!(self.state, State::Ready | State::Quiet)
            && !self.held()
            && self.hosts.iter().all(|h| h.lost().is_none());
        Control {
            revision: self.ledger.number(),
            ready,
            problem: self.problem.as_deref(),
            last_loss: self.last_loss.as_deref(),
            running: self.flight.is_some(),
            executing: self.flight.as_ref().is_some_and(Flight::active),
            hold_until: self.hold.filter(|&t| t > self.now),
            conflict: self.ledger.head().is_some() && self.held(),
            quiet: self.state == State::Quiet,
            pending,
            files: self.inventory.len(),
            hosts: self.hosts.len(),
            events: self.events,
            idle_due: self.idle_deadline().is_some_and(|d| d <= self.now)
                && self.flight.is_none()
                && !pending,
        }
    }
    pub fn status(&self) -> Status {
        let control = self.control();
        let mut files = vec![];
        for (id, file) in self.inventory.files(&self.ledger) {
            let key = self.inventory.key(&self.ledger, &file).to_owned();
            let known = self.outcomes.known(&self.ledger, &file).cloned();
            let phase = self.scheduler.state(id).map(|(_, phase)| phase);
            let current = control.ready
                && !control.quiet
                && phase == Some(Phase::Settled)
                && self
                    .inventory
                    .index
                    .as_ref()
                    .and_then(|i| i.current(&self.ledger, &file))
                    .is_some()
                && known.as_ref().is_some_and(|k| plan::trusted(k, &key));
            files.push(FileStatus {
                file,
                key,
                current,
                known,
                phase,
            });
        }
        Status {
            revision: control.revision,
            ready: control.ready,
            problem: control.problem.map(str::to_owned),
            last_loss: control.last_loss.map(str::to_owned),
            running: control.running,
            executing: control.executing,
            hold_until: control.hold_until,
            conflict: control.conflict,
            files,
            hosts: self.hosts.iter().map(|h| h.started().host.pid).collect(),
            events: control.events,
            idle_due: control.idle_due,
        }
    }
}
