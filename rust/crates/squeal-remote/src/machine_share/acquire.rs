use super::*;
use crate::{
    disk_recheck::DiskRecheck,
    provider::{MachineGone, MachineRequest, ReleaseReason, Sharing, record_of},
    registry::WorktreeKey,
};
use owner::close;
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
            let record = record_of(&*m, &r, (self.o.now)(), Some(self.template));
            self.target = m.ssh().clone();
            self.machine = Some(m);
            self.incarnation += 1;
            self.disk = DiskRecheck::default();
            if leased {
                let shared = record.shareable();
                let id = record.id.clone();
                let stale = claimed.as_ref().filter(|r| r.id != id);
                self.track(
                    self.db
                        .change(|rows| share::recording_acquired(rows, record, stale)),
                );
                if shared {
                    self.lease.hold(&id)?
                } else {
                    self.lease.drop_hold()
                }
            } else {
                self.track(self.db.record(record))
            }
        } else if !self.awake() {
            self.wake()?
        }
        if self.ended() {
            return Err(ENDING.into());
        }
        self.shared.last.store((self.o.now)(), Ordering::Release);
        Ok(self.publish(true).expect("reached machine"))
    }
    fn wake(&mut self) -> Result<()> {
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
                }
                return Err(provider_error(e));
            }
        };
        self.incarnation += 1;
        self.disk.wake();
        if let Some(ssh) = woke
            && !share::same_target(&self.target, &ssh)
        {
            close(&self.o, &self.target, &id);
            self.log(format!(
                "remote machine {id} woke at {} (was {})",
                ssh.destination, self.target.destination
            ));
            self.target = ssh;
            let key = MachineKey {
                provider: &(&self.o.lane.provider).into(),
                id: &id.into(),
            };
            self.track(
                self.db
                    .change(|rows| share::retargeting(rows, key, &self.target)),
            );
        }
        Ok(())
    }
    pub fn forget(&mut self, id: &str) {
        self.lease.drop_hold();
        self.machine = None;
        self.publish(false);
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
