//! 032 D16, row 356. Start the validation SessionStart handed to a clone
//! that was still Starting. One thread, one bounded attempt per intent, in
//! acceptance order, after Ready (never delaying it). Permission is the
//! existing native Preflight at execution, not the acceptance. The effect is
//! create-if-absent from that Preflight's exact History binding, and the
//! stop and expiry are read again under the intent's own reservation, before
//! any engine. Never a rollback of another registration. No consumer,
//! generation, output, vote or replay.
use super::{Desk, Service, hooks::Binding, in_turn};
use crate::{
    hook_presence::Decision,
    socket::{INTENT_LIFETIME, Intent, Refusal, Settings},
};
use squeal_hooks::{Hook, Lifecycle, Origin};
use std::{
    ffi::OsString,
    io,
    sync::{Arc, PoisonError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// One attempt: the socket's own registration budget.
const ATTEMPT: Duration = Duration::from_secs(2);

/// What a hook needs after its Open to register its worktree (032-595).
pub(super) const TO_REGISTER: Duration = Duration::from_millis(200);

/// The Open of a session that starts.
pub(super) fn starts(hook: &Hook<Lifecycle>) -> bool {
    matches!(&hook.action, Lifecycle::Open { origin, .. } if matches!(origin, Origin::Start { .. }))
}
pub(super) fn ends(hook: &Hook<Lifecycle>) -> bool {
    matches!(hook.action, Lifecycle::EndSession { .. })
}

pub(super) fn spawn(desk: &Arc<Desk>, intents: Vec<Intent>) -> io::Result<Option<JoinHandle<()>>> {
    if intents.is_empty() {
        return Ok(None);
    }
    // `take_intents` ran on this service, so it is set.
    let Some(service) = desk.0.get() else {
        return Ok(None);
    };
    let roots: Vec<OsString> = intents
        .iter()
        .map(|i| i.settings.root.as_os_str().to_owned())
        .collect();
    let worker = desk.clone();
    let started = thread::Builder::new()
        .name("startup-intents".into())
        .spawn(move || {
            if let Some(service) = worker.0.get() {
                // Ignore each outcome: the hook that sent it is gone and
                // nothing waits on it. Later hooks read real state.
                run_batch(service, intents, |service, intent| {
                    let r=service.start_intent(intent); crate::mark(&format!("handoff-{r:?}"),0);
                });
            }
        });
    settle_unstarted(service, &roots, started).map(Some)
}

/// Every taken intent in acceptance order. Each attempt settles its own
/// root as it resolves; whatever ends the batch (an unwinding attempt
/// included) settles the roots of those it never reached. No registry lock
/// is held over an attempt.
fn run_batch(service: &Service, intents: Vec<Intent>, attempt: impl Fn(&Service, Intent)) {
    let roots = intents
        .iter()
        .map(|i| i.settings.root.as_os_str().to_owned())
        .collect();
    let _batch = Batch(service, roots);
    for intent in intents {
        attempt(service, intent);
    }
}

/// Settles a whole batch's stop evidence when the batch ends. Settling a
/// root an attempt already settled changes nothing: roots are published
/// once, at Ready.
struct Batch<'a>(&'a Service, Vec<OsString>);

impl Drop for Batch<'_> {
    fn drop(&mut self) {
        let mut registry = self
            .0
            .registry
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for root in &self.1 {
            registry.settle_intent(root);
        }
    }
}

/// A thread that never started resolves nothing: settle every taken
/// intent's stop evidence before the error surfaces.
fn settle_unstarted<T>(
    service: &Service,
    roots: &[OsString],
    started: io::Result<T>,
) -> io::Result<T> {
    if started.is_err() {
        let mut registry = service
            .registry
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for root in roots {
            registry.settle_intent(root);
        }
    }
    started
}

/// Settles one intent's stop evidence on every exit of its attempt,
/// unwinding included, after any slot it created is visible.
struct Settle<'a>(&'a Service, OsString);

impl Drop for Settle<'_> {
    fn drop(&mut self) {
        let mut registry = self
            .0
            .registry
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        registry.settle_intent(&self.1);
    }
}

/// What one intent did, for tests. Never reported to a hook.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Started {
    /// Voided, expired, stopping, or the root is not absent: not its to start.
    Skipped,
    /// Its Preflight, or the check under its own reservation, said no.
    Ineligible,
    Registered,
}

/// Deterministic test cuts between permission and effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cut {
    /// After the Preflight allowed a start, before the reservation.
    Permitted,
    /// The intent holds `Starting` and the history drained; before the
    /// fresh stop and expiry check.
    Reserved,
}

impl Service {
    /// The Ready boundary (032-369). `take` flips the desk to Ready and takes
    /// the queue; it runs under the registry lock, and the roots it took
    /// (conflicted ones never start) are published before the lock is
    /// released. Every Stats reads the registry under that lock, so none
    /// served after the flip misses them. Lock order: registry, then the
    /// desk's queue; the desk never takes the registry under its queue.
    pub(super) fn take_intents(&self, take: impl FnOnce() -> Vec<Intent>) -> Vec<Intent> {
        let mut registry = self.registry.lock().unwrap();
        let intents = take();
        registry.publish_intents(
            intents
                .iter()
                .filter(|i| !i.conflicted())
                .map(|i| i.settings.root.as_os_str()),
        );
        intents
    }

    pub(super) fn start_intent(&self, intent: Intent) -> Result<Started, Refusal> {
        self.start_intent_cut(intent, &|_| ())
    }

    pub(super) fn start_intent_cut(
        &self,
        intent: Intent,
        cut: &dyn Fn(Cut),
    ) -> Result<Started, Refusal> {
        let _settle = Settle(self, intent.settings.root.as_os_str().to_owned());
        let now = Instant::now();
        if intent.conflicted() || intent.expired(now) || self.registry.lock().unwrap().stopping {
            return Ok(Started::Skipped);
        }
        let end = (intent.accepted + INTENT_LIFETIME).min(now + ATTEMPT);
        // A root with an engine or a transition is not this intent's.
        if self
            .registry
            .lock()
            .unwrap()
            .engine(&intent.settings.root, end)?
            .is_some()
        {
            return Ok(Started::Skipped);
        }
        // Permission: the existing Preflight, which joins or creates the
        // root's History binding. Its legacy migration is the same a hook's
        // own SessionStart Preflight performs.
        // Another worktree's start delays this one, it does not cancel it.
        let launch = in_turn(end, || {
            self.preflight(&intent.settings, &intent.hook, None, end)
        })?;
        let (binding, decision) = launch.intent(&self.scratch)?;
        if decision != Decision::Open {
            return Ok(Started::Ineligible);
        }
        self.start_absent(intent.settings.clone(), &binding, end, cut, &|| {
            !intent.expired(Instant::now())
        })
    }

    /// 032-595: a session's start could not register because another process
    /// wrote to the store, or it has no time left to start validation. Its
    /// host gives it no second try, so the worktree starts here, as from an
    /// intent. Never the session: its next hook registers it.
    pub(super) fn start_unattended(&self, settings: Settings) -> Result<Started, Refusal> {
        let end = Instant::now() + ATTEMPT;
        let absent = || self.registry.lock().unwrap().engine(&settings.root, end);
        if absent()?.is_some() {
            return Ok(Started::Skipped);
        }
        let (binding, decision) = in_turn(end, || self.root_preflight(&settings, end))?;
        if decision != Decision::Open {
            return Ok(Started::Ineligible);
        }
        self.start_absent(settings, &binding, end, &|_| (), &|| true)
    }

    /// Re-use the same history reservation and drain, but do not perform
    /// a hook preflight here: a status query cannot lift a stop.
    pub(super) fn resume(&self, settings: Settings, end: Instant) -> crate::socket::Reply {
        self.validate(&settings)?;
        let root = settings.root.as_os_str().to_owned();
        let allowed = || {
            let now = super::hooks::now()?;
            crate::hook_presence::resumable(&self.scratch, &settings.root, now, end)
                .map_err(super::unavailable)
        };
        if !allowed()? {
            return Err(Refusal::NotRegistered);
        }
        let nonce = super::hooks::history::mint()?;
        let binding = self.join_history(&settings, None, &nonce, end)?;
        let old = self
            .after_votes(&root, end, |r| r.reserve_intent(&binding, end))?
            .ok_or(Refusal::Conflict)?;
        self.close_history(&root, old, Some(end))?;
        if !matches!(allowed(), Ok(true)) {
            self.registry.lock().unwrap().release_starting(&root);
            return Err(Refusal::NotRegistered);
        }
        self.start_reserved(root, settings, end)
    }

    fn start_absent(
        &self,
        settings: Settings,
        binding: &Arc<Binding>,
        end: Instant,
        cut: &dyn Fn(Cut),
        wanted: &dyn Fn() -> bool,
    ) -> Result<Started, Refusal> {
        cut(Cut::Permitted);
        // Create only if absent, from that exact binding. A normal
        // registration (equal settings or not) or a successor binding wins
        // and is never touched.
        let root = settings.root.as_os_str().to_owned();
        let reserve = || self.after_votes(&root, end, |r| r.reserve_intent(binding, end));
        let Some(old) = in_turn(end, reserve)? else {
            return Ok(Started::Skipped);
        };
        // Drain the binding's FIFO; on success the slot is our `Starting`,
        // which excludes every other registration change for this root.
        self.close_history(&root, old, Some(end))?;
        cut(Cut::Reserved);
        let open = wanted() && matches!(self.decision_now(&settings, end), Ok(Decision::Open));
        if !open {
            // Our own reservation, before any engine: nothing to retire.
            self.registry.lock().unwrap().release_starting(&root);
            return Ok(Started::Ineligible);
        }
        self.start_reserved(root, settings, end)?;
        Ok(Started::Registered)
    }
}

#[cfg(test)]
#[path = "../../tests/service/intent.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/service/intent_pending.rs"]
mod pending_tests;
