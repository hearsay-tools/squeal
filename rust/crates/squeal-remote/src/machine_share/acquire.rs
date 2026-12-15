use super::*;
use crate::{
    disk_recheck::DiskRecheck,
    provider::{MachineGone, MachineRequest, ReleaseReason, Sharing, record_of},
    registry::WorktreeKey,
};
use owner::{PendingFresh, close};

impl PendingFresh {
    pub(super) fn record(&self, owner: &Owner<'_>, wait: Duration) -> std::io::Result<bool> {
        let record = record_of(
            &*self.machine,
            &owner.request(),
            (owner.o.now)(),
            Some(owner.template),
        );
        owner.db.try_change_within(wait, |rows| {
            // A replacement may have a new ID, never an existing shared ID.
            if rows.iter().any(|m| {
                MachineKey::of(&record).matches(m) && (record.shareable() || m.shareable())
            }) {
                return false;
            }
            let stale = self.stale.as_ref().filter(|old| {
                !rows.iter().any(|m| {
                    MachineKey::of(old).matches(m)
                        && m.status == crate::provider::MachineStatus::Deleting
                })
            });
            share::recording_acquired(rows, record, stale);
            true
        })
    }
}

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
                let gone = self.db.cancellable(&self.shared.exit).claim_before_use(
                    key,
                    (o.now)(),
                    |r| {
                        self.provider
                            .reattach(r, &o.lane.provider_config, &o.env)
                            .release(ReleaseReason::Unused, signal)
                    },
                    &*o.log,
                )?;
                if self
                    .machine
                    .as_ref()
                    .is_some_and(|m| gone.as_ref().is_some_and(|id| id == m.id()))
                {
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
    pub fn reach(&mut self) -> Result<Machine> {
        if self.ended() {
            return Err(ENDING.into());
        }
        // Never provision over a previous answer whose cleanup is still owed.
        self.cleanup_pending()?;
        let leased = self.leases();
        let claimed = self.claim(leased).map_err(provider_error)?;
        if self.ended() {
            return Err(ENDING.into());
        }
        if self.machine.is_none() {
            let r = MachineRequest {
                claimed: claimed.as_ref(),
                ..self.request()
            };
            let m = self
                .provider
                .acquire(&r, &self.o.lane.provider_config)
                .map_err(provider_error)?;
            let id = JsString::from(m.id());
            let shared = self.provider.traits().shareable(m.capabilities());
            let m = if claimed.as_ref().is_some_and(|r| r.id == id) {
                let record = record_of(&*m, &r, (self.o.now)(), Some(self.template));
                self.edit_owned(&id, |rows, _| share::recording_acquired(rows, record, None))?;
                m
            } else if leased || shared {
                self.register_fresh(
                    PendingFresh {
                        machine: m,
                        stale: claimed,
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
        self.shared.last.store((self.o.now)(), Ordering::Release);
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
