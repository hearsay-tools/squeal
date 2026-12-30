//! 032-510: the end of a Claude turn, from the waiter of the same Stop. Only
//! the fast Stop records it, inside 2 s. Its loss leaves every waiter on
//! Pending for good. `waiter_lock/NOTES.md`, "A lost end of turn".
use super::{Admission, native::Client};
use crate::{
    consumers::{self, Key},
    scratch::Scratch,
    socket::native::{Prior, Stamp},
    writer,
};
use squeal_hooks::{Action, Event, Harness, Hook, shell::Fault};
use squeal_store::StoreKind;
use std::sync::atomic::AtomicBool;

const MISS: Fault = Fault("hook unavailable");

/// Owned: it outlives the waiter's own admission.
pub struct LateEnd {
    pub key: Key,
    hook: Hook,
}

impl Admission<'_> {
    /// Only for the waiter Claude started at a main session's Stop, at `stop`.
    pub fn late_end(&self, stop: i64) -> Option<LateEnd> {
        let input = self.call.input;
        let mut hook = self.hook.clone();
        let Action::Prepare(p) = &mut hook.action else {
            return None;
        };
        if hook.harness != Harness::ClaudeCode
            || input.agent.is_some()
            || !matches!(p.event, Event::Wait { .. })
            || input.event_name.as_ref().is_none_or(|name| *name != "Stop")
        {
            return None;
        }
        p.event = Event::EndTurn {
            continued: false,
            stop: Some(stop),
        };
        let key = super::plan::key(self.call).ok()?;
        Some(LateEnd { key, hook })
    }
}

impl LateEnd {
    /// The turn while it is still open. `None`: ended, or no such session.
    pub fn open(&self, scratch: &Scratch) -> Result<Option<Stamp>, Fault> {
        writer::snapshot(scratch, StoreKind::Main, |tx| {
            match self.key.resolve(tx)? {
                Some(pin) if pin.turn(tx)?.idle.is_none() => {
                    consumers::preflight(tx, &self.key, Some(&pin), self.hook.harness)
                }
                _ => Ok(None),
            }
        })
        .map_err(|e| crate::invocation::missed(file!(), line!(), &e))
    }

    /// One attempt at exactly this turn. The daemon refuses a turn that moved
    /// or already ended, so an unknown outcome may be tried again.
    pub fn record(&self, client: Client, engine: String, turn: Stamp) -> Result<(), Fault> {
        let (prior, live) = (Prior::Expected(turn), AtomicBool::new(false));
        client
            .admit_ready(Some(engine), prior, self.hook.clone(), &live)
            .and_then(|exchange| exchange.finish())
            .map_err(|e| crate::invocation::missed(file!(), line!(), &e))
    }
}
