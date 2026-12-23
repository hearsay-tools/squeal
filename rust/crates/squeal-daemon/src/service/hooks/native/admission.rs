//! One stamped live Claude Wait, even if the same turn is settling Stop.
//! A Pending token is not authority to read or deliver. As for Slow, the
//! client sleeps; no lifecycle gate, SQL snapshot or worker waits for End.
use super::*;
use drive::{DirectIdle, State, Step};
use squeal_hooks::stop::IdleWait;

pub(super) fn direct(hook: &Hook, prior: &Prior) -> bool {
    hook.harness == Harness::ClaudeCode
        && hook.agent == "main"
        && matches!((&hook.action, prior), (Action::Prepare(p), Prior::Expected(stamp))
            if matches!(p.event, Event::Wait { .. }) && stamp.leave.is_none()
               && p.generation.as_ref() == Some(&stamp.generation))
}

impl Service {
    pub(in crate::service) fn admit_idle(
        &self,
        settings: &Settings,
        id: &str,
        hook: &Hook,
        prior: &Prior,
        end: Instant,
        encode: impl FnOnce(Target, HookReply) -> Reply,
    ) -> Reply {
        let engine = self
            .registry
            .lock()
            .unwrap()
            .active(&settings.root, id, end)?;
        let mut unexposed = None;
        let result = self.engine_event(engine.clone(), Some(settings), hook, end, |ctx| {
            let reply = ctx.start_idle(hook, prior)?;
            if let HookReply::Pending { wait, .. } = &reply {
                let (_, pin) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
                unexposed = Some((pin.clone(), wait.clone()));
                // The outer event still fences the exact engine and receipt
                // after encoding. A writer alone cannot orphan this token.
                encode(Target::Engine(id.into()), reply)
            } else {
                ctx.recheck()?;
                ctx.check_quiescent()?;
                ctx.encode_engine(hook, id, reply, encode)
            }
        });
        if result.is_err()
            && let Some((pin, wait)) = unexposed
        {
            let _ = engine.book.cancel(&pin, &wait);
        }
        result
    }
}

impl<'a> Call<'a> {
    fn start_idle(&mut self, hook: &Hook, prior: &Prior) -> Result<HookReply> {
        let Prior::Expected(stamp) = prior else {
            return Err(Refusal::Invalid);
        };
        let mut step = Step::take(self, hook)?;
        let Event::Wait { timeout_ms } = step.prepare().event else {
            return Err(Refusal::Invalid);
        };
        let comparison = self.compare_for_entry(hook, prior)?;
        let (_, pin) = self.pins.as_ref().ok_or(Refusal::Conflict)?;
        let pin = pin.clone();
        let machine = IdleWait::new(step.entry().clock.started(), timeout_ms, Some(pin.turn()));
        step.bind_policy(peer_idle::policy(self)?);
        step.set_direct_idle(DirectIdle::Tentative { epoch: stamp.turn });
        // The same entry clock and window name the same waiter, back after a
        // lost reply. Another waiter still finds the slot Busy.
        self.book
            .replace_idle(&pin, |parked| {
                parked.as_ref().is_some_and(|p| p.same_wait(step.prepare()))
            })
            .map_err(refusal)?;
        let reply = step.pending(self, State::Idle(machine), 250)?;
        let HookReply::Pending { ref wait, .. } = reply else {
            return Err(Refusal::Failed);
        };
        if matches!(comparison, Compared::Writing) {
            return Ok(reply);
        }
        // Keep immediate wake for ready news. Even this local checkout must
        // exclude a writer that started after comparison or after parking.
        let poll = Hook {
            action: Action::Poll(wait.clone()),
            ..hook.clone()
        };
        drive(self, &poll).inspect_err(|_| {
            let _ = self.book.cancel(&pin, wait);
        })
    }

    pub(in crate::service::hooks) fn confirm_idle(
        &mut self,
        mut step: Step<'a>,
        epoch: u64,
    ) -> Result<HookReply> {
        let prior = Prior::Expected(crate::socket::native::Stamp {
            generation: step.prepare().generation.clone().ok_or(Refusal::Conflict)?,
            turn: epoch,
            leave: None,
        });
        let (_, pin) = self.pins.as_ref().ok_or(Refusal::Conflict)?;
        let who = pin.identity();
        let hook = Hook {
            harness: who.harness,
            agent: who.agent.clone(),
            session: who.session.clone(),
            action: Action::Prepare(Box::new(step.prepare().clone())),
        };
        // Compare the original durable epoch, never the local receipt turn.
        // Only a writer at this exact gate may defer. Lifecycle Busy, failed
        // reads and mismatches terminate without authorizing any operation.
        let comparison = self.compare_for_entry(&hook, &prior)?;
        if matches!(comparison, Compared::Writing) {
            return step.defer(self, 250);
        }
        step.set_direct_idle(DirectIdle::Confirmed);
        self.resume_idle(step)
    }
}
