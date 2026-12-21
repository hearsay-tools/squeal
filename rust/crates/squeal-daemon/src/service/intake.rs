//! 032 D16, row 356. Start the validation SessionStart handed to a clone
//! that was still Starting. One thread, one bounded attempt per intent, in
//! acceptance order, after Ready (never delaying it). Permission is the
//! existing native Preflight at execution, not the acceptance. The effect is
//! create-if-absent from that Preflight's exact History binding, and the
//! stop and expiry are read again under the intent's own reservation, before
//! any engine. Never a rollback of another registration. No consumer,
//! generation, output, vote or replay.
use super::{Desk, Service};
use crate::{
    hook_presence::Decision,
    socket::{INTENT_LIFETIME, Intent, Refusal},
};
use std::{
    io,
    sync::Arc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// One attempt: the socket's own registration budget.
const ATTEMPT: Duration = Duration::from_secs(2);

pub(super) fn spawn(desk: &Arc<Desk>, intents: Vec<Intent>) -> io::Result<Option<JoinHandle<()>>> {
    if intents.is_empty() {
        return Ok(None);
    }
    let desk = desk.clone();
    thread::Builder::new()
        .name("startup-intents".into())
        .spawn(move || {
            if let Some(service) = desk.0.get() {
                for intent in intents {
                    // Ignore the outcome: the hook that sent it is gone and
                    // nothing waits on it. Later hooks read real state.
                    let _ = service.start_intent(intent);
                }
            }
        })
        .map(Some)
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
    pub(super) fn start_intent(&self, intent: Intent) -> Result<Started, Refusal> {
        self.start_intent_cut(intent, &|_| ())
    }

    pub(super) fn start_intent_cut(
        &self,
        intent: Intent,
        cut: &dyn Fn(Cut),
    ) -> Result<Started, Refusal> {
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
        let launch = self.preflight(&intent.settings, &intent.hook, None, end)?;
        let (binding, decision) = launch.intent(&self.scratch)?;
        if decision != Decision::Open {
            return Ok(Started::Ineligible);
        }
        cut(Cut::Permitted);
        // Create only if absent, from that exact binding. A normal
        // registration (equal settings or not) or a successor binding wins
        // and is never touched.
        let Some(old) = self
            .registry
            .lock()
            .unwrap()
            .reserve_intent(&binding, end)?
        else {
            return Ok(Started::Skipped);
        };
        let root = intent.settings.root.as_os_str().to_owned();
        // Drain the binding's FIFO; on success the slot is our `Starting`,
        // which excludes every other registration change for this root.
        self.close_history(&root, old, Some(end))?;
        cut(Cut::Reserved);
        let open = !intent.expired(Instant::now())
            && matches!(self.decision_now(&intent.settings, end), Ok(Decision::Open));
        if !open {
            // Our own reservation, before any engine: nothing to retire.
            self.registry.lock().unwrap().release_starting(&root);
            return Ok(Started::Ineligible);
        }
        self.start_reserved(root, intent.settings, end)?;
        Ok(Started::Registered)
    }
}

#[cfg(test)]
#[path = "../../tests/service/intent.rs"]
mod tests;
