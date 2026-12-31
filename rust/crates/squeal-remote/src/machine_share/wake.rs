//! A fresh request may beat the lane's backoff after an unsuccessful wake.
//! One chance for the entire machine, not one per runner or per edit.
use super::*;

// A sustained burst buys at most twelve extra attempts a minute.
const EARLY_MS: i64 = 5_000;
/// Wakes for one request, its own included. Then the edit waits for the next
/// request: a machine that never answers would cost its idle time forever.
/// A hook that fails woke no machine, so only the pauses limit it.
const WAKES: usize = 3;

/// The wait after a failed connection, the first one at 0.
pub(crate) fn backoff_ms(failures: usize) -> i64 {
    [30, 60, 120, 300, 600][failures.min(4)] * 1000
}

#[derive(Default)]
pub(super) struct Wake {
    /// A lane's wake, or a request since then, has no connection yet.
    pub(super) failed: bool,
    /// No lane has connected since the last wake, whoever asked for it.
    unanswered: bool,
    running: bool,
    asked: bool,
    next: i64,
    /// Tries since the last request. Runners that call the hook one after the
    /// other are one try.
    tries: usize,
    /// Those that woke the machine.
    wakes: usize,
    /// No timer wakes the machine before this.
    due: i64,
}
impl Wake {
    pub(super) fn begin(&mut self, now: i64) {
        // Requests arriving after this point can ask again if the hook fails.
        self.asked = false;
        self.running = true;
        if self.tries == 0 || now >= self.due {
            self.tries += 1;
        }
    }
    pub(super) fn end(&mut self, woke: bool, by_lane: bool, now: i64) {
        self.running = false;
        self.unanswered = true;
        // A request during the hook starts the count after this wake.
        if woke && self.tries > 0 {
            self.wakes += 1;
        }
        // An early wake for a request does not push the timer's own out.
        let due = self.due;
        self.pause(now);
        if now < due {
            self.due = self.due.min(due);
        }
        // A command that woke the machine owes no lane anything.
        self.failed |= by_lane;
    }
    /// The machine did not wake, or it sleeps again.
    pub(super) fn pause(&mut self, now: i64) {
        self.due = now.saturating_add(backoff_ms(self.tries.saturating_sub(1)));
    }
    fn renew(&mut self) {
        self.tries = 0;
        self.wakes = 0;
    }
}
impl SharedMachine {
    /// A lane is about to connect after a wake that a command began. Only a
    /// request makes that connection owed, not a scan of the install watch.
    pub(super) fn await_connection(&self) {
        let mut w = self.shared.wake.lock().unwrap();
        w.failed |= w.unanswered && w.asked;
    }
    /// ssh let a command in, so whatever fails now is no matter of waking.
    /// The wake hook's success is no answer: ssh can refuse while it starts.
    pub(crate) fn wake_answered(&self) {
        *self.shared.wake.lock().unwrap() = wake::Wake::default();
    }
    pub(crate) fn request_wake_retry(&self) {
        let mut w = self.shared.wake.lock().unwrap();
        if w.unanswered || w.running {
            w.asked = true;
        }
        w.renew();
    }
    /// A command, or a wait that connects by itself, is a request too.
    pub(crate) fn renew_wakes(&self) {
        self.shared.wake.lock().unwrap().renew();
    }
    fn asleep(&self) -> bool {
        let retries = self.shared.retries.try_lock();
        retries.is_ok_and(|r| r.is_none())
    }
    /// A timer may wake the machine for a connection that is still owed.
    pub(crate) fn may_wake(&self) -> bool {
        let asleep = self.asleep();
        let w = self.shared.wake.lock().unwrap();
        let due = w.asked || (self.now)() >= w.due;
        asleep && w.failed && !w.running && w.wakes < WAKES && due
    }
    pub(crate) fn wakes_spent(&self) -> bool {
        let asleep = self.asleep();
        let w = self.shared.wake.lock().unwrap();
        asleep && w.failed && w.wakes >= WAKES
    }
    /// Nothing has called the hook since the last request.
    pub(crate) fn asked_anew(&self) -> bool {
        self.shared.wake.lock().unwrap().tries == 0
    }
    pub(crate) fn wake_retry_in(&self) -> Option<u64> {
        let w = self.shared.wake.lock().unwrap();
        (w.failed && w.asked && !w.running)
            .then(|| w.next.saturating_sub((self.now)()).max(1) as u64)
    }
    /// What `allow_wake_retry` would say, without taking it.
    pub(crate) fn has_wake_retry(&self, fresh: bool) -> bool {
        let w = self.shared.wake.lock().unwrap();
        if !w.failed {
            return fresh;
        }
        !w.running && (self.now)() >= w.next && (w.asked || fresh)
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
