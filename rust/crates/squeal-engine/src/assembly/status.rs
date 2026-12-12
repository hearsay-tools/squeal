use super::*;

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
        self.hold = until;
        self.scheduler.hold_until(until);
    }
    pub fn set_idle(&mut self, idle: bool) {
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
        let (idle, unused) = squeal_policy::worktree_exits(&self.config.loaded.policy);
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
                self.scheduler.set_overloaded(slot(id)?, load > bound);
            }
        }
        Ok(())
    }
    pub fn active_tier(&self) -> Option<&squeal_scheduler::Tier> {
        self.flight.as_ref().map(|f| &f.tier)
    }
    pub fn status(&self) -> Status {
        let ready = self.problem.is_none()
            && self.pass.is_none()
            && self.deferred.is_none()
            && !self.reconciling
            && !self.restart
            && self.state == State::Ready
            && !self.held()
            && self.hosts.iter().all(|h| h.lost().is_none());
        let mut files = vec![];
        for (id, file) in self.inventory.files(&self.ledger) {
            let key = self.inventory.key(&self.ledger, &file).to_owned();
            let known = self.outcomes.known(&self.ledger, &file).cloned();
            let phase = self.scheduler.state(id).map(|(_, phase)| phase);
            let current = ready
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
            revision: self.ledger.number(),
            ready,
            problem: self.problem.clone(),
            last_loss: self.last_loss.clone(),
            running: self.flight.is_some(),
            executing: self.flight.as_ref().is_some_and(Flight::active),
            hold_until: self.hold.filter(|&t| t > self.now),
            conflict: self.ledger.head().is_some() && self.held(),
            files,
            hosts: self.hosts.iter().map(|h| h.started().host.pid).collect(),
            events: self.events,
            idle_due: self.idle_deadline().is_some_and(|d| d <= self.now)
                && self.flight.is_none()
                && self.pending().is_none(),
        }
    }
}
