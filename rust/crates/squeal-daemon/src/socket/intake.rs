//! 032 D16, row 356. Bounded validation intent accepted while Starting.
//! One lock orders admission, the Ready flip (which takes the queue once)
//! and Stopping (which clears it). Settings stay in this process's memory:
//! never on disk, in arguments, logs, Stats, errors or Debug.
use super::{Lifecycle, Refusal, Reply, Settings};
use squeal_hooks::Hook;
use squeal_json::object;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU8, Ordering::SeqCst},
};
use std::time::{Duration, Instant};

/// Distinct roots, as the registry's per-clone root bound.
pub const MAX_INTENTS: usize = 16;
/// All retained intents together, each counted as its complete frame.
pub const MAX_BYTES: usize = 1 << 20;
/// From acceptance; a duplicate never renews it (the launch cap).
pub const LIFETIME: Duration = Duration::from_secs(30);

/// Settings and the hook identity the existing Preflight needs, nothing else.
pub struct Intent {
    pub settings: Settings,
    pub hook: Hook,
    pub accepted: Instant,
    conflicted: bool,
}

impl Intent {
    #[cfg(test)]
    pub(crate) fn for_test(settings: Settings, hook: Hook, accepted: Instant) -> Self {
        Self {
            settings,
            hook,
            accepted,
            conflicted: false,
        }
    }
    pub fn expired(&self, now: Instant) -> bool {
        now >= self.accepted + LIFETIME
    }
    /// A later intent for the same root disagreed: neither starts.
    pub fn conflicted(&self) -> bool {
        self.conflicted
    }
}

#[derive(Default)]
struct Queue {
    taken: bool,
    entries: Vec<Intent>,
    bytes: usize,
}

pub(super) struct Intake {
    state: Arc<AtomicU8>,
    queue: Mutex<Queue>,
}

/// Everything an entry retains, as its request frame encodes it: settings
/// with the hook identity (session, agent, command, skill, event source).
fn size(settings: &Settings, hook: &Hook) -> Option<usize> {
    let hook = hook.encode().ok()?;
    let frame = settings.params(hook).ok()?;
    Some(squeal_json::to_string(&frame).len())
}

fn accepted() -> Reply {
    Ok(object! {"intent" => "accepted"})
}

impl Intake {
    pub fn new(state: Arc<AtomicU8>) -> Self {
        Self {
            state,
            queue: Mutex::default(),
        }
    }

    /// `ready` is a confirmed nonacceptance on this incarnation. Every other
    /// refusal leaves nothing behind. No entry is accepted after the take.
    pub fn admit(&self, settings: Settings, hook: Hook, now: Instant) -> Reply {
        let mut q = self.queue.lock().unwrap();
        match Lifecycle::load(&self.state) {
            Lifecycle::Ready if q.taken => return Ok(object! {"intent" => "ready"}),
            Lifecycle::Starting if !q.taken => (),
            _ => return Err(Refusal::Unavailable),
        }
        let root = settings.root.as_os_str();
        if let Some(e) = q
            .entries
            .iter_mut()
            .find(|e| e.settings.root.as_os_str() == root)
        {
            if e.settings == settings && !e.conflicted && !e.expired(now) {
                return accepted();
            }
            e.conflicted = true;
            return Err(Refusal::Conflict);
        }
        let Some(bytes) = size(&settings, &hook) else {
            return Err(Refusal::Invalid);
        };
        if q.entries.len() >= MAX_INTENTS || q.bytes + bytes > MAX_BYTES {
            return Err(Refusal::Busy);
        }
        q.bytes += bytes;
        crate::mark("admitted",0);
        q.entries.push(Intent {
            settings,
            hook,
            accepted: now,
            conflicted: false,
        });
        accepted()
    }

    /// Starting to Ready and the only take, atomically for admission.
    pub fn ready(&self) -> Vec<Intent> {
        let mut q = self.queue.lock().unwrap();
        let flipped = self
            .state
            .compare_exchange(
                Lifecycle::Starting as u8,
                Lifecycle::Ready as u8,
                SeqCst,
                SeqCst,
            )
            .is_ok();
        if !flipped || q.taken {
            q.taken = true;
            q.entries.clear();
            return vec![];
        }
        q.taken = true;
        q.bytes = 0;
        std::mem::take(&mut q.entries)
    }

    /// A stop that comes while the start still waits for a store (032-592).
    /// `false`: it is over.
    pub fn abandon(&self) -> bool {
        let mut q = self.queue.lock().unwrap();
        let starting = Lifecycle::load(&self.state) == Lifecycle::Starting;
        if starting {
            self.state.store(Lifecycle::Stopping as u8, SeqCst);
            *q = Queue {
                taken: true,
                ..Queue::default()
            };
        }
        starting
    }

    /// Stopping accepts nothing and drops what was never taken.
    pub fn stopping(&self) {
        let mut q = self.queue.lock().unwrap();
        self.state.store(Lifecycle::Stopping as u8, SeqCst);
        q.taken = true;
        q.bytes = 0;
        q.entries.clear();
    }

    #[cfg(test)]
    pub fn pending(&self) -> (usize, usize) {
        let q = self.queue.lock().unwrap();
        (q.entries.len(), q.bytes)
    }
}

#[cfg(test)]
#[path = "../../tests/socket/intake.rs"]
mod tests;
