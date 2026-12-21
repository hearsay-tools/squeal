//! 032 D16, row 356. Start the validation SessionStart handed to a clone
//! that was still Starting. One thread, one bounded attempt per intent, in
//! acceptance order, after Ready (never delaying it). Permission is the
//! existing native Preflight at execution, not the acceptance. The effect is
//! fenced: a stop that landed after the permission retires the start.
//! No consumer, generation, output, vote or replay.
use super::{Desk, Service};
use crate::socket::{
    INTENT_LIFETIME, Intent, Refusal, Request,
    native::{Operation, Reply},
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
    Skipped,
    Ineligible,
    Registered,
    Retired,
}

impl Service {
    pub(super) fn start_intent(&self, intent: Intent) -> Result<Started, Refusal> {
        let now = Instant::now();
        if intent.conflicted() || intent.expired(now) || self.registry.lock().unwrap().stopping {
            return Ok(Started::Skipped);
        }
        let end = (intent.accepted + INTENT_LIFETIME).min(now + ATTEMPT);
        let Intent { settings, hook, .. } = intent;
        // An existing registration is not this intent's to start or retire.
        if self
            .registry
            .lock()
            .unwrap()
            .engine(&settings.root, end)?
            .is_some()
        {
            return Ok(Started::Skipped);
        }
        let op = Operation::Preflight;
        let request = Request::Native {
            settings: settings.clone(),
            op: op.clone(),
            hook: hook.clone(),
        };
        let reply = self.dispatch(request, end)?;
        if !matches!(
            Reply::decode(&op, &hook, &reply)?,
            Reply::Prelude { eligible: true, .. }
        ) {
            return Ok(Started::Ineligible);
        }
        let registered = self.register(settings.clone(), None, end)?;
        let id = registered["registration"]
            .as_str()
            .ok_or(Refusal::Failed)?
            .to_owned();
        let fence = Instant::now() + ATTEMPT;
        match self.stopped_now(&settings, fence) {
            Ok(false) => Ok(Started::Registered),
            // Stopped since the permission, or unknown: fail closed.
            _ => {
                self.unregister(&settings.root, &id, fence)?;
                Ok(Started::Retired)
            }
        }
    }
}
