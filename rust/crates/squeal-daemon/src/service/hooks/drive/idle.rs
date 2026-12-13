//! End without a Stop handoff, or drive one cancellable idle observation.
use super::*;
use crate::{service::unavailable, writer};
use settlement::Action as Write;
use squeal_hooks::{
    Answer,
    stop::{IdleAction, IdleWait},
};
use squeal_store::StoreKind;

pub(super) fn run(ctx: &mut Live<'_>, mut step: Step<'_>) -> Result<Reply> {
    let Event::Wait { timeout_ms } = step.prepare().event else {
        return Err(Refusal::Unavailable);
    };
    let (consumer, receipt) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let clock = step.clock();
    let turn = receipt.turn();
    let mut initial = IdleWait::new(clock.started(), timeout_ms, Some(turn));
    let machine = match step.state_mut() {
        Some(State::Idle(m)) => m,
        None => &mut initial,
        _ => return Err(Refusal::Invalid),
    };
    let idle = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        if !consumer.current(tx)? {
            return Err(rusqlite::Error::InvalidQuery);
        }
        Ok(consumer.turn(tx)?.idle)
    })
    .map_err(unavailable)?;
    if idle
        .as_ref()
        .is_some_and(|i| !i.files.is_empty() || i.new_files)
    {
        return Err(Refusal::Unavailable);
    }
    let view = stop::View {
        turn,
        idle: idle.is_some(),
        ..Default::default()
    };
    let action = machine.poll(
        clock.now(),
        Some(&view),
        &stop::Idle::default(),
        &stop::Files::new(),
        &[],
    );
    match action {
        IdleAction::Pending { wait, trim: None } => {
            if step.state_mut().is_none() {
                step.pending(ctx, State::Idle(initial), wait.retry_ms)
            } else {
                step.defer(ctx, wait.retry_ms)
            }
        }
        IdleAction::TouchSeen => {
            let reply = Reply::Answer {
                generation: Some(consumer.generation().clone()),
                report: None,
                answer: Answer::Silent,
            };
            checked(&reply)?;
            step.finish(ctx)?;
            if immediate(ctx, Write::Seen(now()?), |_| Ok(true))? != Applied::Done {
                return Err(Refusal::Conflict);
            }
            Ok(reply)
        }
        _ => Err(Refusal::Conflict),
    }
}
