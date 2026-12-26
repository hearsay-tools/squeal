//! A fresh request may beat the lane's backoff after an unsuccessful wake.
//! One chance for the entire machine, not one per runner or per edit.
use super::*;

// A sustained burst buys at most twelve extra attempts a minute.
const EARLY_MS: i64 = 5_000;

#[derive(Default)]
pub(super) struct Wake {
    /// A lane's wake, or a request since then, has no connection yet.
    pub(super) failed: bool,
    /// No lane has connected since the last wake, whoever asked for it.
    unanswered: bool,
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
    pub(super) fn end(&mut self, by_lane: bool) {
        self.running = false;
        self.unanswered = true;
        // A command that woke the machine owes no lane anything.
        self.failed |= by_lane;
    }
}
impl SharedMachine {
    /// A lane is about to connect after a wake that a command began. Only a
    /// request makes that connection owed, not a scan of the install watch.
    pub(super) fn await_connection(&self) {
        let mut w = self.shared.wake.lock().unwrap();
        w.failed |= w.unanswered && w.asked;
    }
    /// A lane connected, or the machine refused it. Being reached is no
    /// answer: ssh can refuse while the machine starts.
    pub(crate) fn wake_answered(&self) {
        *self.shared.wake.lock().unwrap() = wake::Wake::default();
    }
    pub(crate) fn request_wake_retry(&self) {
        let mut w = self.shared.wake.lock().unwrap();
        if w.unanswered || w.running {
            w.asked = true;
        }
    }
    pub(crate) fn wake_retry_in(&self) -> Option<u64> {
        let w = self.shared.wake.lock().unwrap();
        (w.failed && w.asked && !w.running)
            .then(|| w.next.saturating_sub((self.now)()).max(1) as u64)
    }
    /// A missing runner can get a brand new lane on every gap retry. It
    /// shares the same budget as lanes that remember their last refusal.
    pub(crate) fn allow_wake_retry(&self, fresh: bool, force: bool) -> bool {
        let mut w = self.shared.wake.lock().unwrap();
        if !w.failed {
            return fresh || force;
        }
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
