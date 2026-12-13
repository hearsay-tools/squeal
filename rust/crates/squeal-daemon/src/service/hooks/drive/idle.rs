//! End without a Stop handoff, or drive one cancellable idle observation.
use super::*;
use crate::{
    context, delivery,
    hook_read::{self, Mode, News, Plan},
    hook_view::Owner,
    service::unavailable,
    stop_facts::Facts,
    writer,
};
use settlement::Action as Write;
use squeal_hooks::{
    Answer,
    stop::{IdleAction, IdleWait},
};
use squeal_store::StoreKind;
use std::io;

pub(super) fn run(ctx: &mut Live<'_>, step: Step<'_>) -> Result<Reply> {
    match step.prepare().event {
        Event::Wait { timeout_ms } => wait(ctx, step, timeout_ms),
        _ => end_turn(ctx, step),
    }
}

fn observe<T>(
    ctx: &Live<'_>,
    prepare: &Prepare,
    mode: Mode<'_>,
    plan: Plan<'_>,
    decide: impl FnOnce(hook_read::Step<'_>) -> io::Result<T>,
) -> Result<T> {
    let (consumer, receipt) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;

    let request = hook_read::Request {
        pin: consumer,
        turn: receipt.turn(),
        harness: receipt.identity().harness,
        endpoint: true,
        process: prepare.process.as_ref(),
        command: &prepare.command,
        at: now()?,
        end: ctx.deadline,
    };
    let value = request
        .observe(ctx.scratch, mode, ctx.presence()?, plan, decide)
        .map_err(unavailable)?;
    ctx.presence()?;
    Ok(value)
}

fn owner<'a>(ctx: &Live<'a>) -> Result<Owner<'a>> {
    Owner::bind(
        ctx.scratch,
        ctx.handle,
        ctx.settings,
        ctx.handle.incarnation(),
    )
    .map_err(unavailable)
}

// A full reconcile can wait for an active JS call to finish. Choose before
// reading, not as a fallback for a torn or failed fresh attempt.
fn busy(owner: &Owner<'_>, by: Instant) -> Result<bool> {
    let status = owner.inspect(by).map_err(unavailable)?;
    Ok(status.refining
        || !status.ready
        || status
            .files
            .iter()
            .any(|f| matches!(f.phase, Some(squeal_scheduler::Phase::Running(_)))))
}

fn end_turn(ctx: &mut Live<'_>, step: Step<'_>) -> Result<Reply> {
    let harness = step.harness();
    let reply = Reply::Answer {
        generation: ctx.pins.as_ref().map(|(c, _)| c.generation().clone()),
        report: None,
        answer: if harness == Harness::OpenCode {
            Answer::EndTurn { ended: true }
        } else {
            Answer::Silent
        },
    };
    checked(&reply)?;
    // As in delivery.endTurn, a proven absent consumer needs no checkout.
    let Some((_, pin)) = &ctx.pins else {
        step.finish(ctx)?;
        return Ok(reply);
    };
    let stop::Entry::End { pending_only } = stop::enter(
        harness,
        &step.prepare().event,
        true,
        pin.turn(),
        step.clock().started(),
        0.,
    ) else {
        return Err(Refusal::Invalid);
    };
    let owner = owner(ctx)?;
    // Waiting for a complete listing would lose the at-end refinement cut.
    // An inspection can record pending work, never prove current results.
    let mode = if busy(&owner, ctx.deadline)? {
        Mode::Pending(&owner)
    } else {
        Mode::Fresh(&owner)
    };
    let (idle, guard) = observe(ctx, step.prepare(), mode, Plan::Facts, |read| {
        read.recheck()?;
        let facts = read.facts.expect("Facts plan");
        Ok((facts.end_turn(pending_only, None), read.guard))
    })?;
    step.finish(ctx)?;
    let action = Write::End {
        at_revision: idle.revision,
        idle,
    };
    if immediate(ctx, action, move |tx| guard.revalidate(tx))? != Applied::Done {
        return Err(Refusal::Conflict);
    }
    Ok(reply)
}

fn poll(machine: &mut IdleWait, clock: Clock, facts: &Facts<'_>) -> IdleAction {
    machine.poll(
        clock.now(),
        Some(&facts.view(None)),
        facts.idle.as_ref().unwrap_or(&stop::Idle::default()),
        &facts.files(),
        &facts.entries(),
    )
}

fn wait(ctx: &mut Live<'_>, mut step: Step<'_>, timeout_ms: u32) -> Result<Reply> {
    let (consumer, receipt) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let clock = step.clock();
    let turn = receipt.turn();
    let mut initial = IdleWait::new(clock.started(), timeout_ms, Some(turn));
    let by = clock.started() + u64::from(timeout_ms);
    // Nothing to select in-turn or with no owed scope. In particular do not
    // wake a quiet engine to prove there is nothing to read.
    let scope = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        if !consumer.current(tx)? {
            return Err(rusqlite::Error::InvalidQuery);
        }
        Ok(consumer
            .turn(tx)?
            .idle
            .is_some_and(|i| !i.files.is_empty() || i.new_files))
    })
    .map_err(unavailable)?;
    if clock.now() >= by {
        return timeout(ctx, step);
    }
    let retry_ms = if scope {
        let owner = owner(ctx)?;
        // A pending inspection cannot authorize a wake. It can trim when
        // both the pending lanes and the durable inventory still match.
        let mut probe = IdleWait::new(clock.started(), timeout_ms, Some(turn));
        let (action, prior, guard) = observe(
            ctx,
            step.prepare(),
            Mode::Pending(&owner),
            Plan::Facts,
            |read| {
                let facts = read.facts.as_ref().expect("Facts plan");
                let action = poll(&mut probe, clock, facts);
                if matches!(action, IdleAction::Pending { trim: Some(_), .. }) {
                    read.recheck()?
                }
                Ok((action, read.facts.unwrap().idle, read.guard))
            },
        )?;
        match action {
            IdleAction::Pending { wait, trim } => {
                if let Some(next) = trim {
                    let prior = prior.ok_or(Refusal::Conflict)?;
                    step.win(ctx)?;
                    if immediate(ctx, Write::Trim { prior, next }, move |tx| {
                        guard.revalidate(tx)
                    })? != Applied::Done
                    {
                        return Err(Refusal::Conflict);
                    }
                }
                wait.retry_ms
            }
            IdleAction::TouchSeen => return timeout(ctx, step),
            IdleAction::Silent => return Err(Refusal::Conflict),
            IdleAction::Wake(_) => return claim(ctx, step, initial, &owner),
        }
    } else {
        let machine = match step.state_mut() {
            Some(State::Idle(m)) => m,
            None => &mut initial,
            _ => return Err(Refusal::Invalid),
        };
        let view = stop::View {
            turn,
            ..Default::default()
        };
        match machine.poll(
            clock.now(),
            Some(&view),
            &stop::Idle::default(),
            &stop::Files::new(),
            &[],
        ) {
            IdleAction::Pending { wait, .. } => wait.retry_ms,
            IdleAction::TouchSeen => return timeout(ctx, step),
            _ => return Err(Refusal::Conflict),
        }
    };
    park(ctx, step, initial, retry_ms)
}

fn park(ctx: &Live<'_>, mut step: Step<'_>, initial: IdleWait, retry_ms: u32) -> Result<Reply> {
    if step.state_mut().is_none() {
        step.pending(ctx, State::Idle(initial), retry_ms)
    } else {
        step.defer(ctx, retry_ms)
    }
}

fn timeout(ctx: &mut Live<'_>, step: Step<'_>) -> Result<Reply> {
    let reply = Reply::Answer {
        generation: Some(pin(ctx)?.identity().action.clone()),
        report: None,
        answer: if step.harness() == Harness::ClaudeCode {
            Answer::Silent
        } else {
            Answer::Text(None)
        },
    };
    checked(&reply)?;
    step.finish(ctx)?;
    if immediate(ctx, Write::Seen(now()?), |_| Ok(true))? != Applied::Done {
        return Err(Refusal::Conflict);
    }
    Ok(reply)
}

fn claim(
    ctx: &mut Live<'_>,
    mut step: Step<'_>,
    mut initial: IdleWait,
    owner: &Owner<'_>,
) -> Result<Reply> {
    let lease = step.claim(ctx)?;
    let clock = step.clock();
    let news = News {
        event: context::Event::Idle,
        edited: false,
        at_revision: None,
        handed: if step.handed() {
            Some(&pin(ctx)?.identity().action)
        } else {
            None
        },
    };
    let prepare = step.prepare().clone();
    let machine = match step.state_mut() {
        Some(State::Idle(m)) => m,
        None => &mut initial,
        _ => return Err(Refusal::Invalid),
    };
    let mode = if busy(owner, ctx.deadline)? {
        Mode::History(owner.environment())
    } else {
        Mode::Fresh(owner)
    };
    let (outcome, delta) = observe(ctx, &prepare, mode, Plan::Both(news), |read| {
        read.recheck()?;
        let facts = read.facts.expect("Both plan");
        let delta = read.delta.expect("Both plan");
        if !delta.missing.is_empty() || delta.forget_rest {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok((poll(machine, clock, &facts), delta))
    })?;
    match outcome {
        IdleAction::Wake(_) => wake(ctx, lease, step.harness(), delta.prepared),
        IdleAction::Pending { wait, .. } => {
            // Wake disappeared under reservation. Recheck trim with pending
            // lanes on the next step, not with the delivery's history view.
            lease.abandon();
            park(ctx, step, initial, wait.retry_ms)
        }
        IdleAction::TouchSeen => {
            lease.abandon();
            timeout(ctx, step)
        }
        IdleAction::Silent => Err(Refusal::Conflict),
    }
}

fn wake(
    ctx: &Live<'_>,
    lease: Lease<'_>,
    harness: Harness,
    prepared: delivery::Prepared,
) -> Result<Reply> {
    let generation = pin(ctx)?.identity().action.clone();
    let text = prepared
        .text
        .filter(|t| !t.is_empty() && prepared.vote)
        .ok_or(Refusal::Unavailable)?;
    let answer = if harness == Harness::ClaudeCode {
        Answer::Wake(text)
    } else {
        Answer::Text(Some(text))
    };
    lease.offer(ctx, prepared.bundle, |id| match prepared.pi {
        Some(registration) => Reply::PiAnswer {
            generation,
            report: Some(id),
            answer,
            registration,
        },
        None => Reply::Answer {
            generation: Some(generation),
            report: Some(id),
            answer,
        },
    })
}
