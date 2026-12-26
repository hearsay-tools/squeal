//! A fresh request may beat the lane's backoff after an unsuccessful wake.
//! One chance for the entire machine, not one per runner or per edit.
use super::*;

// A sustained burst buys at most twelve extra attempts a minute.
const EARLY_MS: i64 = 5_000;

#[derive(Default)]
pub(super) struct Wake {
    pub(super) failed: bool,
    running: bool,
    asked: bool,
    next: i64,
}
impl Wake {
    pub(super) fn begin(&mut self) {
        // Requests arriving after this point can ask again if the hook fails.
        self.asked = false;
        self.running = true;
    }
    pub(super) fn denied(&mut self) {
        self.running = false;
        self.failed = true;
    }
}
impl SharedMachine {
    pub(crate) fn request_wake_retry(&self) {
        if let Some(w) = self.shared.wake.lock().unwrap().as_mut() {
            w.asked = true;
        }
    }
    pub(crate) fn wake_retry_in(&self) -> Option<u64> {
        let wake = self.shared.wake.lock().unwrap();
        let w = wake.as_ref()?;
        (w.asked && !w.running).then(|| w.next.saturating_sub((self.now)()).max(1) as u64)
    }
    /// A missing runner can get a brand new lane on every gap retry. It
    /// shares the same budget as lanes that remember their last refusal.
    pub(crate) fn allow_wake_retry(&self, fresh: bool, force: bool) -> bool {
        let mut wake = self.shared.wake.lock().unwrap();
        let Some(w) = wake.as_mut() else {
            return fresh || force;
        };
        let now = (self.now)();
        if w.running || now < w.next {
            return false;
        }
        if !w.asked && !force {
            return fresh;
        }
        w.asked = false;
        w.next = now.saturating_add(EARLY_MS);
        true
    }
}
