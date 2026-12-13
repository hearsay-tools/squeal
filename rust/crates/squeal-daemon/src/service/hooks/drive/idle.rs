//! End without a Stop handoff, or drive one cancellable idle observation.
mod history;
use history::{check_policy, check_read};
mod wake;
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
use squeal_scheduler::Phase;
use squeal_store::StoreKind;
use std::io;

pub(super) fn run<'a>(ctx: &mut Live<'a>, step: Step<'a>) -> Result<Reply> {
    match step.prepare().event {
        Event::Wait { .. } if ctx.history.is_some() => Err(Refusal::Unavailable),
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
        endpoint: ctx.history.is_none(),
        process: prepare.process.as_ref(),
        command: &prepare.command,
        at: now()?,
        end: ctx.deadline,
    };
    let value = request
        .observe_with(
            ctx.scratch,
            mode,
            || ctx.presence().map(|p| (p, ())),
            plan,
            |s, ()| decide(s),
        )
        .map_err(unavailable)??;
    ctx.presence()?;
    Ok(value)
}

fn owner<'a>(ctx: &Live<'a>) -> Result<Owner<'a>> {
    Owner::bind(
        ctx.scratch,
        ctx.engine()?,
        ctx.settings,
        ctx.engine()?.incarnation(),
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
            .any(|f| matches!(f.phase, Some(Phase::Queued | Phase::Running(_)))))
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
    let live;
    // Waiting for a complete listing would lose the at-end refinement cut.
    // An inspection can record pending work, never prove current results.
    let mode = if ctx.history.is_some() {
        Mode::History(ctx.env)
    } else {
        live = owner(ctx)?;
        if busy(&live, ctx.deadline)? {
            Mode::Pending(&live)
        } else {
            Mode::Fresh(&live)
        }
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

fn empty(machine: &mut IdleWait, clock: Clock, turn: u64) -> IdleAction {
    let view = stop::View {
        turn,
        ..Default::default()
    };
    machine.poll(
        clock.now(),
        Some(&view),
        &stop::Idle::default(),
        &stop::Files::new(),
        &[],
    )
}

// Own the idle slot even on the first observation. Otherwise a second
// Prepare could skip past a parked waiter when its first poll finds news.
// This token never crosses the socket. Step::take restores the same clock.
fn checkout<'a>(ctx: &mut Live<'a>, mut step: Step<'a>, timeout_ms: u32) -> Result<Step<'a>> {
    if step.state_mut().is_some() {
        return Ok(step);
    }
    let receipt = pin(ctx)?;
    let who = receipt.identity();
    let machine = IdleWait::new(step.clock().started(), timeout_ms, Some(receipt.turn()));
    let Reply::Pending { wait, .. } = step.pending(ctx, State::Idle(machine), 1)? else {
        return Err(Refusal::Failed);
    };
    let poll = Hook {
        harness: who.harness,
        session: who.session.clone(),
        agent: who.agent.clone(),
        action: Action::Poll(wait),
    };
    Step::take(ctx, &poll)
}

fn has_scope(ctx: &Live<'_>) -> Result<bool> {
    let (consumer, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    // Nothing to select in-turn or with no owed scope. In particular do not
    // wake a quiet engine to prove there is nothing to read.
    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        if !consumer.current(tx)? {
            return Err(rusqlite::Error::InvalidQuery);
        }
        Ok(consumer
            .turn(tx)?
            .idle
            .is_some_and(|i| !i.files.is_empty() || i.new_files))
    })
    .map_err(unavailable)
}

struct Observation {
    action: IdleAction,
    prior: Option<stop::Idle>,
    guard: hook_read::Guard,
}

fn probe(ctx: &Live<'_>, step: &Step<'_>, timeout_ms: u32, mode: Mode<'_>) -> Result<Observation> {
    let clock = step.clock();
    let turn = pin(ctx)?.turn();
    let mut probe = IdleWait::new(clock.started(), timeout_ms, Some(turn));
    let observed = observe(ctx, step.prepare(), mode, Plan::Facts, |read| {
        let facts = read.facts.as_ref().expect("Facts plan");
        let action = poll(&mut probe, clock, facts);
        if matches!(action, IdleAction::Pending { trim: Some(_), .. }) {
            read.recheck()?
        }
        Ok(Observation {
            action,
            prior: read.facts.unwrap().idle,
            guard: read.guard,
        })
    })?;
    check_read(step, &observed)?;
    Ok(observed)
}

fn trim(
    ctx: &mut Live<'_>,
    lease: Option<Lease<'_>>,
    prior: stop::Idle,
    next: stop::Idle,
    guard: hook_read::Guard,
) -> Result<()> {
    let action = Write::Trim { prior, next };
    let applied = match lease {
        Some(lease) => lease.immediate(ctx, action, move |tx| guard.revalidate(tx))?,
        None => immediate(ctx, action, move |tx| guard.revalidate(tx))?,
    };
    if applied != Applied::Done {
        return Err(Refusal::Conflict);
    }
    Ok(())
}

fn wait<'a>(ctx: &mut Live<'a>, step: Step<'a>, timeout_ms: u32) -> Result<Reply> {
    let mut step = checkout(ctx, step, timeout_ms)?;
    check_policy(ctx, &step)?;
    let clock = step.clock();
    let turn = pin(ctx)?.turn();
    let by = clock.started() + u64::from(timeout_ms);
    let scope = has_scope(ctx)?;
    if clock.now() >= by {
        return timeout(ctx, step);
    }
    let retry_ms = if scope {
        let owner = owner(ctx)?;
        // A pending inspection cannot authorize a wake. It can trim when
        // both the pending lanes and the durable inventory still match.
        // A tentative Wake is terminal in H. Poll a disposable probe on
        // the pinned turn so the actual machine can decide under claim.
        let observed = probe(ctx, &step, timeout_ms, Mode::Pending(&owner))?;
        match observed.action {
            IdleAction::Pending { wait, trim: change } => {
                if let Some(next) = change {
                    let prior = observed.prior.ok_or(Refusal::Conflict)?;
                    step.win(ctx)?;
                    trim(ctx, None, prior, next, observed.guard)?;
                }
                wait.retry_ms
            }
            IdleAction::TouchSeen => return timeout(ctx, step),
            IdleAction::Silent => return Err(Refusal::Conflict),
            IdleAction::Wake(_) => return wake::claim(ctx, step, &owner),
        }
    } else {
        let Some(State::Idle(machine)) = step.state_mut() else {
            return Err(Refusal::Invalid);
        };
        match empty(machine, clock, turn) {
            IdleAction::Pending { wait, .. } => wait.retry_ms,
            IdleAction::TouchSeen => return timeout(ctx, step),
            _ => return Err(Refusal::Conflict),
        }
    };
    step.defer(ctx, retry_ms)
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
    // A queued job can outlive its ticket, including Claude's touch grace.
    let by = ctx.deadline;
    if immediate(ctx, Write::Seen(now()?), move |_| Ok(Instant::now() < by))? != Applied::Done {
        return Err(Refusal::Conflict);
    }
    Ok(reply)
}
