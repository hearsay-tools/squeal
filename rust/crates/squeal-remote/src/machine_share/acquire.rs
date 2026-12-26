use super::*;
use crate::{
    disk_recheck::DiskRecheck,
    provider::{MachineGone, MachineRequest, ReleaseReason, Sharing, record_of},
    registry::WorktreeKey,
};
use owner::{PendingFresh, close};

impl Owner<'_> {
    fn leases(&self) -> bool {
        if let Some(m) = &self.machine {
            return self.provider.traits().shareable(m.capabilities());
        }
        match self.provider.traits().sharing {
            Sharing::Always => true,
            Sharing::Never => false,
            Sharing::WhenSleepsOnIdle => !self.db.read().machines.iter().any(|m| {
                m.provider == self.o.lane.provider.as_str()
                    && m.worktree_id == self.o.worktree_id.as_str()
                    && !m.shareable()
            }),
        }
    }
    fn claim(&mut self, leased: bool) -> MachineResult<Option<MachineRecord>> {
        let o = &self.o;
        let signal = Some(&*self.shared.exit);
        if !leased {
            if !self.awake() {
                let key = WorktreeKey {
                    provider: &(&o.lane.provider).into(),
                    worktree_id: &(&o.worktree_id).into(),
                };
                let db = self.db.cancellable(&self.shared.exit);
                let Some(row) = db.claim_for_use(key, (o.now)())? else {
                    return Ok(None);
                };
                if row.shareable() {
                    return Err("private machine replaced by a shared machine".into());
                }
                if row.status != crate::provider::MachineStatus::Deleting {
                    return Ok(Some(row));
                }
                self.provider
                    .reattach(&row, &o.lane.provider_config, &o.env)
                    .release(ReleaseReason::Unused, signal)?;
                db.change(|rows| crate::registry::forgetting_claim(rows, &row))?;
                self.log(format!(
                    "remote machine {} was being deleted; released it, acquiring another",
                    row.id
                ));
                if self.machine.as_ref().is_some_and(|m| row.id == m.id()) {
                    self.machine = None;
                    self.publish(false);
                }
            }
            return Ok(None);
        }
        if let Some(slot) = &o.slot
            && slot.held().is_none()
            && !slot.claim(signal)?
        {
            return Err(format!(
                "pool {} is full: no lease is free now",
                o.pool.as_deref().unwrap_or_default()
            )
            .into());
        }
        if self.awake()
            && self
                .machine
                .as_ref()
                .is_some_and(|m| self.lease.confirmed(&m.id().into()))
        {
            return Ok(None);
        }
        // Only a claim is cancellable. The same share must still be able to
        // detach, evict or claim a failed removal after the exit signal fires.
        let clock = crate::lease::LeaseClock {
            now: (o.now)(),
            here: machine_scope(),
            daemon_live: self.live,
        };
        let claim = self
            .db
            .cancellable(&self.shared.exit)
            .claim_lease(self.claimant, clock)?;
        if let Some(record) = &claim {
            self.lease.hold(&record.id)?
        } else {
            self.lease.drop_hold()
        }

        if let Some(m) = &self.machine {
            if claim.as_ref().is_some_and(|r| r.id == m.id()) {
                return Ok(None);
            }
            self.log(format!(
                "remote machine {} is no longer this worktree's; reaching another",
                m.id()
            ));
            close(o, &self.target, m.id());
            self.machine = None;
            self.publish(false);
        }
        Ok(claim)
    }
    pub fn reach(&mut self, retry: bool) -> Result<Machine> {
        let waking = !retry && self.shared.retries.lock().unwrap().is_none();
        if waking {
            self.shared
                .wake
                .lock()
                .unwrap()
                .get_or_insert_default()
                .begin();
        }
        let answer = self.try_reach(retry);
        if waking {
            // Record the outcome here, not when discovery polls the reply:
            // the machine can have gone back to sleep by then. A failure
            // claiming the lease before wake also leaves the request open.
            let mut wake = self.shared.wake.lock().unwrap();
            if answer.is_ok() {
                *wake = None;
            } else {
                wake.as_mut().unwrap().denied();
            }
        }
        answer
    }
    fn try_reach(&mut self, retry: bool) -> Result<Machine> {
        *self.shared.slept.lock().unwrap() = None;
        if self.ended() {
            return Err(ENDING.into());
        }
        // Never provision over a previous answer whose cleanup is still owed.
        self.cleanup_pending()?;
        let leased = self.leases();
        let predecessor = self.claim(leased).map_err(provider_error)?;
        // Only a shared lease is a request to wake instead of provisioning.
        let claimed = predecessor.as_ref().filter(|_| leased);
        if self.ended() {
            return Err(ENDING.into());
        }
        if self.machine.is_none() {
            let r = MachineRequest {
                claimed,
                ..self.request()
            };
            let m = self
                .provider
                .acquire(&r, &self.o.lane.provider_config)
                .map_err(provider_error)?;
            let id = JsString::from(m.id());
            let shared = self.provider.traits().shareable(m.capabilities());
            let m = if claimed.is_some_and(|r| r.id == id) {
                let record = record_of(&*m, &r, (self.o.now)(), Some(self.template));
                self.edit_owned(&id, |rows, _| share::recording_acquired(rows, record, None))?;
                m
            } else if leased || shared {
                self.register_fresh(
                    PendingFresh {
                        machine: m,
                        stale: predecessor,
                    },
                    &id,
                    shared,
                )?
            } else {
                let record = record_of(&*m, &r, (self.o.now)(), Some(self.template));
                self.track(self.db.record(record));
                m
            };
            self.target = m.ssh().clone();
            self.machine = Some(m);
            self.incarnation += 1;
            self.disk = DiskRecheck::default();
        } else if !self.awake() {
            self.wake(leased)?
        }
        if self.ended() {
            return Err(ENDING.into());
        }
        if !retry {
            self.shared.retries.lock().unwrap().get_or_insert_default();
            self.shared.last.store((self.o.now)(), Ordering::Release);
        }
        Ok(self.publish(true).expect("reached machine"))
    }
    fn register_fresh(
        &mut self,
        fresh: PendingFresh,
        id: &JsString,
        shared: bool,
    ) -> Result<Box<dyn RemoteMachine>> {
        let wait = Duration::from_millis(crate::registry::lock::LOCK_WAIT_MS);
        match fresh.record(self, wait) {
            Ok(true) => {
                if shared {
                    if let Err(e) = self.lease.hold(id) {
                        self.release_fresh(fresh.machine, id);
                        return Err(
                            format!("remote machine {id}: heartbeat not started: {e}").into()
                        );
                    }
                } else {
                    self.lease.drop_hold();
                }
                Ok(fresh.machine)
            }
            Ok(false) => {
                self.discard();
                Err(format!("remote machine {id} already registered").into())
            }
            Err(e) => {
                self.pending = Some(fresh);
                self.log(format!("remote machines file not written: {e}"));
                if !self.ended() {
                    self.cleanup_pending()?;
                }
                Err(format!("remote machine {id} not registered: {e}").into())
            }
        }
    }
    fn wake(&mut self, leased: bool) -> Result<()> {
        let m = self.machine.as_mut().unwrap();
        let id = m.id().to_owned();
        let _writer = if m.git_current().is_some() {
            Some(self.shared.git.writer(&self.shared.exit, None)?)
        } else {
            None
        };
        let woke = match m.wake(Some(&self.shared.exit)) {
            Ok(target) => target,
            Err(e) => {
                if e.is::<MachineGone>() && !self.ended() {
                    self.log(format!(
                        "remote machine {id} is gone ({e}); the next reach acquires another"
                    ));
                    close(&self.o, &self.target, &id);
                    self.forget(&id);
                } else if leased {
                    self.edit_owned(&id.into(), |_, _| {})?;
                }
                return Err(provider_error(e));
            }
        };
        let moved = woke.filter(|ssh| !share::same_target(&self.target, ssh));
        if leased {
            self.edit_owned(&(&id).into(), |rows, key| {
                if let Some(ssh) = &moved {
                    share::retargeting(rows, key, ssh);
                }
            })?;
        }
        self.incarnation += 1;
        self.disk.wake();
        if let Some(ssh) = moved {
            close(&self.o, &self.target, &id);
            self.log(format!(
                "remote machine {id} woke at {} (was {})",
                ssh.destination, self.target.destination
            ));
            self.target = ssh;
            if !leased {
                let key = MachineKey {
                    provider: &(&self.o.lane.provider).into(),
                    id: &id.into(),
                };
                self.track(
                    self.db
                        .change(|rows| share::retargeting(rows, key, &self.target)),
                );
            }
        }
        Ok(())
    }
    pub fn forget(&mut self, id: &str) {
        if self.leases() {
            if let Err(e) = self.edit_owned(&id.into(), share::forgetting_machine) {
                self.log(e.to_string());
            }
            self.discard();
            return;
        }
        self.discard();
        let key = MachineKey {
            provider: &(&self.o.lane.provider).into(),
            id: &id.into(),
        };
        self.track(self.db.change(|rows| share::forgetting_machine(rows, key)));
    }
}
fn provider_error(e: Box<dyn std::error::Error + Send + Sync>) -> Error {
    match e.downcast::<Error>() {
        Ok(err) => *err,
        Err(e) => Error::Other(e.to_string()),
    }
}
