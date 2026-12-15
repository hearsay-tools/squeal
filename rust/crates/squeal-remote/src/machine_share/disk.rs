use super::*;
use crate::{
    disk_check::{DiskProbe, DiskVerdict},
    disk_recheck::{DiskDecision, Replacement},
    provider::ReleaseReason,
};

impl SharedMachine {
    /// Call inside the lane startup gate. A FreshMachine retries once; Held and
    /// Refused carry the next permitted probe time, not an ordinary connect loss.
    pub fn check_disk(
        &self,
        incarnation: u64,
        probe: impl FnOnce() -> std::result::Result<DiskProbe, String> + Send + 'static,
    ) -> Result<DiskDecision> {
        self.call(move |o| o.check(incarnation, probe))
    }
}
impl Owner<'_> {
    fn check(
        &mut self,
        incarnation: u64,
        probe: impl FnOnce() -> std::result::Result<DiskProbe, String>,
    ) -> Result<DiskDecision> {
        if self.ended() {
            return Err(ENDING.into());
        }
        if incarnation != self.incarnation || !self.awake() {
            return Err("the remote machine changed before the disk check".into());
        }
        let m = self.machine.as_mut().unwrap();
        let id = m.id().to_owned();
        let replace = self.provider.traits().replace_on_slow_disk
            && m.capabilities().sleep_on_idle
            && self.lease.holds(&(&id).into());
        let mut remove = || {
            if self.shared.exit.load(Ordering::Acquire) || !self.lease.holds(&(&id).into()) {
                return Err("remote machine no longer held".into());
            }
            self.shared.removing.store(true, Ordering::Release);
            if let Some(snapshot) = self.shared.current.lock().unwrap().as_mut() {
                snapshot.awake = false;
            }
            owner::close(&self.o, &self.target, &id);
            m.release(ReleaseReason::WorktreeRemoved, None)
                .map_err(|e| e.to_string())
        };
        let decision = self.disk.check(
            self.o.lane.disk_check,
            &*self.o.now,
            probe,
            replace.then_some(Replacement {
                budget: &mut self.budget,
                remove: &mut remove,
            }),
        );
        if self.shared.removing.load(Ordering::Acquire) {
            if matches!(decision, DiskDecision::FreshMachine { .. }) {
                self.forget(&id);
            } else if !self.ended() {
                self.publish(true);
            }
            self.shared.removing.store(false, Ordering::Release);
        }
        let note = match &decision {
            DiskDecision::FreshMachine { text } => {
                self.log(format!("remote machine {id}: {text}"));
                Some(format!("{text}; acquiring a fresh machine instead"))
            }
            DiskDecision::Refused { refusal, kept } => {
                self.log(format!("remote machine {id}: {refusal}"));
                if let Some(why) = kept {
                    self.log(format!("remote machine {id} kept: {why}"));
                }
                Some(format!("{refusal}; refused (onSlowDisk \"refuse\")"))
            }
            DiskDecision::Proceed(verdict) => match verdict {
                DiskVerdict::Healthy(probe) => {
                    self.log(format!(
                        "remote machine {id}: disk {:.2} ms/sync",
                        probe.median_ms
                    ));
                    if self.degraded {
                        (self.o.note)(&format!("remote {id}: disk within its limit again"));
                        self.degraded = false
                    }
                    None
                }
                DiskVerdict::Slow { text, .. } => {
                    self.log(format!("remote machine {id}: {text}"));
                    Some(format!(
                        "{text}; runs go there anyway (onSlowDisk \"warn\")"
                    ))
                }
                DiskVerdict::Unmeasured(why) => {
                    self.log(format!("remote machine {id}: disk not measured: {why}"));
                    None
                }
                DiskVerdict::Skipped => None,
            },
            DiskDecision::Cached | DiskDecision::Held(_) => None,
        };
        if let Some(text) = note {
            self.degraded = true;
            (self.o.note)(&format!("remote {id}: {text}"))
        }
        Ok(decision)
    }
}
