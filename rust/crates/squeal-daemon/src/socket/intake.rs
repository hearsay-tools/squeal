//! 032 D16, row 356. Bounded validation intent accepted while Starting.
//! One lock orders admission, the Ready flip (which takes the queue once)
//! and Stopping (which clears it). Settings stay in this process's memory:
//! never on disk, in arguments, logs, Stats, errors or Debug.
use super::{Lifecycle, Refusal, Reply, Request, Settings};
use squeal_hooks::{Harness, Hook, Lifecycle as Action};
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
/// Time to act after Ready. Opening the stores can itself take longer.
pub const LIFETIME: Duration = Duration::from_secs(30);

/// Settings and the hook identity the existing Preflight needs, nothing else.
pub struct Intent {
    pub settings: Settings,
    pub hook: Hook,
    pub accepted: Instant,
    pub(crate) ready: Instant,
    conflicted: bool,
}

impl Intent {
    #[cfg(test)]
    pub(crate) fn for_test(settings: Settings, hook: Hook, accepted: Instant) -> Self {
        Self {
            settings,
            hook,
            accepted,
            ready: accepted,
            conflicted: false,
        }
    }
    pub fn expired(&self, now: Instant) -> bool {
        now >= self.ready + LIFETIME
    }
    /// A later intent for the same root disagreed: neither starts.
    pub fn conflicted(&self) -> bool {
        self.conflicted
    }
}

// Only one start goes to Preflight per root. Count every waiting session's
// full frame against the budget so a SessionEnd can withdraw just its own.
struct Waiting {
    settings: Settings,
    sessions: Vec<(Hook, usize)>,
    accepted: Instant,
    conflicted: bool,
}

impl Request {
    // Only the shell harnesses end an unpinned session (032-384).
    pub(super) fn shell_end(&self) -> Option<(&std::path::Path, &Hook<Action>)> {
        if let Self::HookLifecycle { root, hook } = self
            && matches!(hook.action, Action::EndSession { generation: None })
            && matches!(
                hook.harness,
                Harness::ClaudeCode | Harness::Codex | Harness::Antigravity
            )
            && hook.agent == "main"
        {
            Some((root, hook))
        } else {
            None
        }
    }
}

#[derive(Default)]
struct Queue {
    taken: bool,
    preparing: bool,
    entries: Vec<Waiting>,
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

fn accepted(preparing: bool) -> Reply {
    let state = if preparing { "preparing" } else { "accepted" };
    Ok(object! {"intent" => state})
}

impl Intake {
    pub fn new(state: Arc<AtomicU8>) -> Self {
        Self {
            state,
            queue: Mutex::default(),
        }
    }

    pub fn preparing(&self, active: bool) {
        self.queue.lock().unwrap().preparing = active;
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
        let q = &mut *q;
        let full = q.entries.len() >= MAX_INTENTS;
        let mut entry = q
            .entries
            .iter_mut()
            .find(|e| e.settings.root.as_os_str() == root);
        if let Some(e) = entry.as_deref_mut() {
            if e.settings != settings || e.conflicted {
                e.conflicted = true;
                return Err(Refusal::Conflict);
            }
            if e.sessions
                .iter()
                .any(|(s, _)| s.harness == hook.harness && s.session == hook.session)
            {
                return accepted(q.preparing);
            }
        }
        let bytes = size(&settings, &hook).ok_or(Refusal::Invalid)?;
        if (entry.is_none() && full) || q.bytes + bytes > MAX_BYTES {
            return Err(Refusal::Busy);
        }
        q.bytes += bytes;
        if let Some(e) = entry {
            e.sessions.push((hook, bytes));
        } else {
            q.entries.push(Waiting {
                settings,
                sessions: vec![(hook, bytes)],
                accepted: now,
                conflicted: false,
            });
        }
        accepted(q.preparing)
    }

    /// Ordered with admission and the take. After the flip the normal
    /// lifecycle endpoint owns SessionEnd. Never undo a settings conflict.
    pub fn withdraw(&self, root: &std::path::Path, end: &Hook<Action>) -> bool {
        let mut q = self.queue.lock().unwrap();
        if Lifecycle::load(&self.state) != Lifecycle::Starting {
            return false;
        }
        if let Some(i) = q
            .entries
            .iter()
            .position(|e| !e.conflicted && e.settings.root.as_os_str() == root.as_os_str())
        {
            let sessions = &mut q.entries[i].sessions;
            if let Some(j) = sessions
                .iter()
                .position(|(s, _)| s.harness == end.harness && s.session == end.session)
            {
                let (_, bytes) = sessions.remove(j);
                if sessions.is_empty() {
                    q.entries.remove(i);
                }
                q.bytes -= bytes;
            }
        }
        true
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
        let ready = Instant::now();
        q.entries
            .drain(..)
            .map(|e| Intent {
                settings: e.settings,
                hook: e.sessions.into_iter().next().unwrap().0,
                accepted: e.accepted,
                ready,
                conflicted: e.conflicted,
            })
            .collect()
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
