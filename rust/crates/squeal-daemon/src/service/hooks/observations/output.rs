//! Stage the reply inside the driver's admission. Only after its final check
//! can the caller publish a delay. A failed admission drops both ID and slot.
use super::*;
use squeal_hooks::WaitId;
use squeal_json::Value;
use std::ops::ControlFlow;

pub(in crate::service) type Outcome<S, D> = ControlFlow<Value, (S, D)>;

pub(in crate::service) trait Output {
    type Delay;
    fn win(&mut self) -> bool;
    fn answer(&mut self, target: Target, reply: Answer) -> Reply;
    fn delay(&mut self, retry_ms: u32) -> Result<Self::Delay>;
}

pub(super) struct Candidate<F> {
    slot: Slot,
    encode: Option<F>,
}

impl<F> Candidate<F> {
    pub(super) fn new(slot: Slot, encode: F) -> Self {
        Self {
            slot,
            encode: Some(encode),
        }
    }

    pub(super) fn into_binding(self) -> Result<(Slot, F)> {
        Ok((self.slot, self.encode.ok_or(Refusal::Conflict)?))
    }

    pub(super) fn publish<P>(
        self,
        outcome: Outcome<P, (WaitId, Value)>,
        progress: impl FnOnce(P) -> Progress,
    ) -> Reply {
        match outcome {
            Break(value) => Ok(value),
            Continue((state, (wait, value))) => {
                self.slot.publish(wait, progress(state))?;
                Ok(value)
            }
        }
    }
}

impl<F: FnOnce(Option<Target>, Answer) -> Reply> Output for Candidate<F> {
    type Delay = (WaitId, Value);

    fn win(&mut self) -> bool {
        self.slot.win().is_ok()
    }
    fn answer(&mut self, target: Target, reply: Answer) -> Reply {
        self.encode.take().ok_or(Refusal::Conflict)?(Some(target), reply)
    }
    fn delay(&mut self, retry_ms: u32) -> Result<Self::Delay> {
        let wait = self.slot.next_id()?;
        let value = self.encode.take().ok_or(Refusal::Conflict)?(
            None,
            Answer::Pending {
                wait: wait.clone(),
                retry_ms,
            },
        )?;
        Ok((wait, value))
    }
}
