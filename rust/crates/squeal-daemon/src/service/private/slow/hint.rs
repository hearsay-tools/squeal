//! A quiet poll can only shorten the next sleep. Reacquire to accept a
//! handoff, start/reset a clock, spend even one name or finish. Don't save a
//! tentative machine, read guard or decision across the gap.
use super::*;
use crate::{
    hook_presence::History,
    hook_read::{self, Mode, Plan},
    hook_registration,
};
use squeal_hooks::stop::{Slow, SlowAction, SlowPhase};

impl Packet<'_> {
    pub(super) fn quiet(
        &self,
        local: &Local,
        issue: &Issue,
        state: &SlowObserver,
    ) -> Result<Option<Instant>> {
        let Action::Prepare(p) = &self.hook.action else {
            return Err(Refusal::Invalid);
        };
        let end = local.deadline.min(Instant::now() + Duration::from_secs(2));
        let at = now()?;
        let root = &self.settings.root;
        let presence = History::slow_hint(self.scratch, root, at, end).map_err(unavailable)?;
        // No child or files. The validated private socket parent only supplies
        // a normalization root for this disposable projection.
        let socket = self.scratch.socket().map_err(unavailable)?;
        let env = hook_registration::environment(
            self.scratch,
            self.settings,
            socket.parent().ok_or(Refusal::Invalid)?,
        )?;
        let req = hook_read::Request {
            pin: issue.turn.consumer(),
            turn: 0,
            harness: self.hook.harness,
            endpoint: false,
            process: p.process.as_ref(),
            command: &p.command,
            at,
            end,
        };
        let wake = req
            .observe(
                self.scratch,
                Mode::RecordedStop(&env),
                presence,
                Plan::Facts,
                |step| {
                    let (machine, head) = state.hint_inputs(&step)?;
                    let facts = step.facts.as_ref().ok_or(io::ErrorKind::InvalidData)?;
                    let mut probe = machine
                        .clone()
                        .rebind_unbound(req.turn, false)
                        .ok_or(io::ErrorKind::InvalidData)?;
                    let sampled = Instant::now();
                    let now = local.evidence.epoch_ms.saturating_add(
                        sampled.saturating_duration_since(local.anchor).as_millis() as u64,
                    );
                    let SlowAction::Pending(next) =
                        probe.poll(now, &facts.view(head), &facts.required())
                    else {
                        return Ok(None);
                    };
                    if !unchanged(machine, probe)? {
                        return Ok(None);
                    }
                    Ok(Some(sampled + Duration::from_millis(next.retry_ms.into())))
                },
            )
            .map_err(unavailable)?;
        if !writer::snapshot(self.scratch, StoreKind::Main, |tx| issue.turn.current(tx))
            .map_err(unavailable)?
        {
            return Err(Refusal::Conflict);
        }
        registry::check(end)?;
        Ok(wake)
    }
}

// The bounded progress representation excludes the local receipt turn.
// A quiet poll changes only last_ms; elapsed time still comes from 190.
fn unchanged(before: &Slow, after: Slow) -> io::Result<bool> {
    let phase = |s: Slow| {
        s.into_progress()
            .map(|p| p.phase)
            .ok_or(io::ErrorKind::InvalidData)
    };
    Ok(match (phase(before.clone())?, phase(after)?) {
        (SlowPhase::AwaitHandoff, SlowPhase::AwaitHandoff) => true,
        (
            SlowPhase::Groups {
                handoff_ms,
                since_ms,
                down_since_ms,
                asked,
            },
            SlowPhase::Groups {
                handoff_ms: handoff,
                since_ms: since,
                down_since_ms: down,
                asked: names,
            },
        ) => handoff_ms == handoff && since_ms == since && down_since_ms == down && asked == names,
        _ => false,
    })
}
