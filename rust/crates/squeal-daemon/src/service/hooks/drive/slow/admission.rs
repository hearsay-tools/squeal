//! First live Slow entry. The receipt turn and durable turn are different clocks.
use super::*;
use crate::{socket::native::Prior, writer};
use squeal_store::StoreKind;

impl Live<'_> {
    pub(in crate::service::hooks) fn direct_slow(
        &mut self,
        hook: &Hook,
        prior: &Prior,
    ) -> Result<Reply> {
        let Prior::Expected(expected) = prior else {
            return Err(Refusal::Conflict);
        };
        let step = Step::take(self, hook)?;
        let id = self.key.identity();
        if id.agent_id != "main"
            || hook.agent != "main"
            || hook.session != id.session_id.as_str()
            || step.prepare().generation.is_some()
            || !matches!(
                hook.harness,
                Harness::ClaudeCode | Harness::Codex | Harness::Antigravity
            )
        {
            return Err(Refusal::Invalid);
        }
        let original = self.owner.exclusive(self.deadline, || {
            self.recheck()?;
            let (consumer, pin) = self.pins.as_ref().ok_or(Refusal::Conflict)?;
            let turn =
                writer::snapshot(self.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx))
                    .map_err(unavailable)?;
            if pin.identity().harness != hook.harness || turn.stamp(None) != *expected {
                return Err(Refusal::Conflict);
            }
            self.book.quiescent(pin).map_err(refusal)?;
            self.recheck()?;
            Ok(turn)
        })?;
        run_with_turn(self, step, Some(original))
    }
}

pub(super) fn begin(
    ctx: &mut Live<'_>,
    step: &mut Step<'_>,
    owner: &Owner<'_>,
    original: Option<TurnStamp>,
) -> Result<Option<Slow>> {
    let clock = step.clock();
    let harness = step.harness();
    let turn = pin(ctx)?.turn();
    // Only the required policy matters here. Do not wait for an engine refresh
    // (or a result) while fast Stop is waiting for our record.
    let ext = owner
        .external(
            now()?,
            step.prepare().process.as_ref(),
            ctx.presence()?,
            ctx.deadline,
        )
        .map_err(unavailable)?;
    let sides = crate::hook_registration::sides(ext.policy())?;
    let policy = stop_facts::Policy::read(ctx.env, &ext, &sides).map_err(|_| Refusal::Failed)?;
    crate::hook_view::check_policy(ctx.env.root(), ext.policy()).map_err(unavailable)?;
    let machine = policy
        .begin_slow(harness, clock.started(), turn)
        .map_err(|_| Refusal::Failed)?;
    if machine.is_some() {
        // Independent registration evidence, not a result or turn decision.
        // Startup can publish a new inventory while we record this entry.
        #[cfg(test)]
        probe::record();
        if let Some(original) = original {
            step.bind_policy(observer::digest(ext.policy()));
            ctx.recheck()?;
            #[cfg(test)]
            probe::effect();
            let (next, _) = ctx
                .book
                .record_wait_stamped(pin(ctx)?, &original, ctx.deadline, |_| Ok(true))
                .map_err(failure)?;
            ctx.advance(next)?;
        } else {
            let c = ctx.pins.as_ref().unwrap().0.clone();
            let check = move |tx: &rusqlite::Transaction<'_>| Ok(c.harness(tx)? == harness);
            if immediate(ctx, Write::RecordWait, check)? != Applied::Done {
                return Err(Refusal::Conflict);
            }
        }
    }
    Ok(machine)
}
