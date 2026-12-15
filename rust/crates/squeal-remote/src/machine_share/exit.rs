use super::*;
use crate::{
    disk_recheck::{ExitRemoval, RemovalFence},
    presence::{WorktreePresence, worktree_presence},
    provider::{MachineStatus, ReleaseReason, record_of},
    registry::{Patch, forgetting_claim},
};
use std::time::Instant;

struct Fence<'a, 'b> {
    owner: &'a mut Owner<'b>,
    id: JsString,
}
impl RemovalFence for Fence<'_, '_> {
    type Claim = MachineRecord;
    fn claim_removal(&mut self) -> std::result::Result<Option<Self::Claim>, String> {
        self.owner
            .lease
            .claim_removal(&self.id)
            .map_err(|e| e.to_string())
    }
    fn remove(&mut self) -> std::result::Result<(), String> {
        self.owner
            .machine
            .as_mut()
            .unwrap()
            .release(ReleaseReason::WorktreeRemoved, None)
            .map_err(|e| e.to_string())
    }
    fn forget_claim(&mut self, claim: Self::Claim) -> std::result::Result<(), String> {
        self.owner
            .db
            .change(|rows| forgetting_claim(rows, &claim))
            .map_err(|e| e.to_string())
    }
}
impl Owner<'_> {
    // Retry only the ownership transaction. The original handle stays out of
    // machine/current, even if a later reach or exit has to finish cleanup.
    pub(super) fn cleanup_pending(&mut self) -> Result<()> {
        let Some(pending) = self.pending.take() else {
            return Ok(());
        };
        let id = JsString::from(pending.machine.id());
        let deadline = Instant::now() + Duration::from_millis(250);
        loop {
            let wait = deadline.saturating_duration_since(Instant::now());
            match pending.record(self, wait) {
                Ok(true) => break,
                Ok(false) => {
                    self.discard();
                    return Err(format!("remote machine {id} already registered").into());
                }
                Err(e) => {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        self.pending = Some(pending);
                        return Err(format!("remote machine {id}: cleanup unresolved: {e}").into());
                    }
                    thread::sleep(left.min(Duration::from_millis(25)));
                }
            }
        }
        self.release_fresh(pending.machine, &id);
        Ok(())
    }
    // The committed lease fences the release. Never run the provider under the lock.
    pub(super) fn release_fresh(&mut self, mut machine: Box<dyn RemoteMachine>, id: &JsString) {
        if let Err(e) = machine.release(ReleaseReason::DaemonExit, None) {
            self.log(format!("remote machine {id} not released: {e}"));
        }
        self.detach(id, Release::Detached);
    }
    pub fn exit(&mut self) {
        if let Err(e) = self.cleanup_pending() {
            self.log(e.to_string());
        }
        self.publish(false);
        let Some(m) = &self.machine else {
            if let Some(id) = self.lease.held().cloned() {
                self.detach(&id, Release::Detached)
            }
            return;
        };
        let id = JsString::from(m.id());
        owner::close(&self.o, &self.target, m.id());
        if !self.provider.traits().shareable(m.capabilities()) {
            return self.exit_private();
        }
        let disk = std::mem::take(&mut self.disk);
        let ours = self.lease.holds(&id);
        if ours && let Err(e) = self.edit_owned(&id, |_, _| {}) {
            self.log(e.to_string());
            return;
        }
        match disk.remove_at_exit(&mut Fence {
            owner: self,
            id: id.clone(),
        }) {
            Ok(ExitRemoval::Removed) => return,
            Ok(ExitRemoval::NotClaimed) => self.log(format!(
                "remote machine {id} not removed at the exit: another worktree holds it"
            )),
            Err(e) => {
                self.log(format!(
                    "remote machine {id} not removed, left to the next prune: {e:?}"
                ));
                return;
            }
            Ok(ExitRemoval::NotPending) => {
                if ours
                    && let Err(e) = self
                        .machine
                        .as_mut()
                        .unwrap()
                        .release(ReleaseReason::DaemonExit, None)
                {
                    self.log(format!("remote machine {id} not released: {e}"))
                }
            }
        }
        self.detach(&id, Release::Detached);
    }
    fn exit_private(&mut self) {
        let now = (self.o.now)();
        let record = record_of(
            &**self.machine.as_ref().unwrap(),
            &self.request(),
            now,
            None,
        );
        let root = self.o.env.root();
        let presence = worktree_presence(root);
        if presence == WorktreePresence::Unknown {
            self.log(format!(
                "remote machine {} kept: its worktree {} could not be checked",
                record.id,
                root.display()
            ))
        }
        let gone = presence == WorktreePresence::Gone;
        let reason = if gone {
            ReleaseReason::WorktreeRemoved
        } else {
            ReleaseReason::DaemonExit
        };
        match self.machine.as_mut().unwrap().release(reason, None) {
            Ok(()) if gone => {
                return self.track(self.db.forget(&record, record.id.as_str(), false));
            }
            Err(e) => self.log(format!("remote machine {} not released: {e}", record.id)),
            _ => {}
        }
        self.track(self.db.update(
            &record,
            Patch {
                status: Some(MachineStatus::Detached),
                detached_at: Some((self.o.now)()),
                ..Default::default()
            },
        ));
    }
    pub fn detach(&mut self, id: &JsString, reason: Release) {
        if let Some(slot) = &self.slot {
            slot.releasing.store(true, Ordering::Release)
        }
        let result = self.lease.release(id, reason);
        if let Some(slot) = &self.slot {
            slot.releasing.store(false, Ordering::Release);
            slot.carry(false)
        }
        let rows = match result {
            Ok(rows) if rows.is_empty() => return,
            Ok(rows) => rows,
            Err(e) => return self.log(format!("remote machine {id}: lease not released: {e}")),
        };
        let provider = self.provider;
        let o = self.o.clone();
        let release = move |r: &MachineRecord, signal: Option<&AtomicBool>| {
            provider
                .reattach(r, &o.lane.provider_config, &o.env)
                .release(ReleaseReason::Unused, signal)
        };
        if reason == Release::Detached {
            share::release_evicted_at_exit(
                self.db.path,
                &rows,
                self.o.evict,
                move |r, c| release(r, Some(c)),
                &*self.o.log,
            );
        } else {
            let exit = self.shared.exit.clone();
            let log = self.o.log.clone();
            let path = self.db.path.to_owned();
            if let Err(e) = thread::Builder::new()
                .name("idle-evictions".into())
                .spawn(move || {
                    Registry::new(&path)
                        .cancellable(&exit)
                        .release_evicted(&rows, release, &*log)
                })
            {
                self.log(format!(
                    "idle evictions left deleting for the next prune: {e}"
                ));
            }
        }
    }
}
