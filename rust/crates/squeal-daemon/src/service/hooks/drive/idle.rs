//! End without a Stop handoff, or drive one cancellable idle observation.
mod history;
mod js;
mod wake;
use super::*;
use crate::{
    context, delivery,
    hook_read::Owner,
    hook_read::{self, Mode, News, Plan},
    registration::{self, evidence::Evidence},
    service::unavailable,
    stop_facts::Facts,
    writer,
};
use history::{check_policy, check_read};
use settlement::Action as Write;
use squeal_hooks::{
    Answer,
    stop::{IdleAction, IdleWait},
};
use squeal_scheduler::Phase;
use squeal_store::StoreKind;
use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub(super) fn run<'a>(ctx: &mut Live<'a>, step: Step<'a>) -> Result<Reply> {
    match step.prepare().event {
        Event::Wait { timeout_ms } if ctx.history.is_some() => match step.entry().harness {
            Harness::Pi | Harness::OpenCode => js::wait(ctx, step, timeout_ms),
            _ => Err(Refusal::Unavailable),
        },
        Event::Wait { timeout_ms } => wait(ctx, step, timeout_ms),
        _ => end_turn(ctx, step),
    }
}

// A full reconcile can wait for an active JS call to finish. Choose before
// reading, not as a fallback for a torn or failed fresh attempt.
fn busy(owner: &Owner<'_>, by: Instant) -> io::Result<bool> {
    let status = owner.inspect(by)?;
    Ok(runs(&status) || status.refining || !status.ready)
}

fn runs(status: &Evidence) -> bool {
    let mut files = status.files.iter();
    files.any(|f| matches!(f.phase, Some(Phase::Queued | Phase::Running(_))))
}

/// Whether only a write or a move of the engine can bring news from here. What
/// it holds back by its clock or in its memory is asked for as before.
fn rests(owner: &Owner<'_>, seen: &registration::Observation, by: Instant) -> bool {
    if seen.conflict || seen.hold_until.is_some() || seen.running || seen.executing {
        return false;
    }
    seen.quiet
        || owner.inspect(by).is_ok_and(|now| {
            let held = now.looks_again || now.files.iter().any(|f| f.grown || f.ended);
            now.ready && !now.refining && !runs(&now) && !held
        })
}

fn end_turn(ctx: &mut Live<'_>, mut step: Step<'_>) -> Result<Reply> {
    let harness = step.entry().harness;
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
    let Some((consumer, pin)) = &ctx.pins else {
        step.finish(ctx)?;
        return Ok(reply);
    };
    let late = match step.prepare().event {
        Event::EndTurn { stop, .. } => stop,
        _ => None,
    }
    .map(|stop| (consumer.clone(), ctx.scratch.clone(), stop));
    let stop::Entry::End { pending_only } = stop::enter(
        harness,
        &step.prepare().event,
        true,
        pin.turn(),
        step.entry().clock.started(),
        0.,
    ) else {
        return Err(Refusal::Invalid);
    };
    let mut reads = 0;
    loop {
        reads += 1;
        let began = Instant::now();
        let (idle, guard) = match ending(ctx, &step, pending_only) {
            Ok(read) => read,
            Err(miss) => {
                reread::again(ctx, miss, reads, began)?;
                continue;
            }
        };
        step.win(ctx)?;
        let action = Write::End {
            at_revision: idle.revision,
            idle,
        };
        // 032-510: Claude's Stop waiter only fills in for a fast Stop that never
        // got here. An end already recorded keeps its own scope and hand-off.
        // No hook may have run since that Stop, checked here again at the write.
        let at = late.clone();
        // The write is refused as stale when what was read has moved, but also
        // for a lost turn. Only the first of these is read again (032-918).
        let moved = Arc::new(AtomicBool::new(false));
        let seen = moved.clone();
        let open = move |tx: &rusqlite::Transaction<'_>| match &at {
            Some((c, scratch, stop))
                if c.turn(tx)?.idle.is_some()
                    || !matches!(
                        crate::waiter_lock::went_on(scratch, c.key(), *stop),
                        Ok(false)
                    ) =>
            {
                Ok(false)
            }
            _ => {
                let same = guard.revalidate(tx)?;
                seen.store(!same, Ordering::Relaxed);
                Ok(same)
            }
        };
        #[cfg(test)]
        if let Some(run) = hook_read::BEFORE_END.take() {
            run();
        }
        match immediate(ctx, action, open) {
            Ok(Applied::Done) => break,
            Ok(Applied::Moved) => (),
            Err(Refusal::Conflict) if moved.load(Ordering::Relaxed) => (),
            Err(refusal) => return Err(refusal),
        }
        // Nothing was written. A late end has its own retry, in the waiter.
        let miss = Miss {
            refusal: Refusal::Conflict,
            moved: late.is_none(),
        };
        reread::again(ctx, miss, reads, began)?;
    }
    ctx.nudge_lint()?;
    Ok(reply)
}

/// What the turn leaves behind, from one read.
fn ending(
    ctx: &Live<'_>,
    step: &Step<'_>,
    pending_only: bool,
) -> std::result::Result<(stop::Idle, hook_read::Guard), Miss> {
    let live;
    // Waiting for a complete listing would lose the at-end refinement cut.
    // An inspection can record pending work, never prove current results.
    let mode = if ctx.history.is_some() {
        Mode::History(ctx.env)
    } else {
        live = ctx.bind_owner(unavailable)?;
        if busy(&live, ctx.deadline).map_err(Miss::read)? {
            Mode::Pending(&live)
        } else {
            Mode::Fresh(&live)
        }
    };
    let read = ctx.project_or(
        pin(ctx)?.identity().harness,
        step.prepare(),
        mode,
        Plan::Facts,
        Miss::read,
        |read, _| {
            read.recheck()?;
            let facts = read.facts.expect("Facts plan");
            Ok((facts.end_turn(pending_only, None), read.guard))
        },
    )?;
    ctx.presence()?;
    Ok(read)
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

/// A live engine stores NULL for a while: each start, and any wide change,
/// withdraws every key before Inventory proves it again. That says nothing
/// about K, so it cannot drop a file still owed at K. The file neither
/// matches nor wakes meanwhile, and a published K2 drops it (032-398).
fn keep_withdrawn(action: IdleAction, facts: &Facts<'_>) -> IdleAction {
    let IdleAction::Pending {
        wait,
        trim: Some(mut next),
    } = action
    else {
        return action;
    };
    let files = facts.files();
    let prior = facts.idle.as_ref();
    for (id, saved) in prior.iter().flat_map(|i| &i.owed) {
        if matches!(saved, stop::Saved::Key(Some(_)))
            && files.get(id).is_some_and(|f| f.key == Some(None))
        {
            next.owed.insert(id.clone(), saved.clone());
        }
    }
    IdleAction::Pending {
        wait,
        trim: (prior != Some(&next)).then_some(next),
    }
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
    let machine = IdleWait::new(
        step.entry().clock.started(),
        timeout_ms,
        Some(receipt.turn()),
    );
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

/// Whether the turn that ended left something to look at. None: it goes on.
fn scope(ctx: &Live<'_>) -> Result<Option<bool>> {
    let (consumer, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    // Nothing to select in-turn or with no owed scope. In particular do not
    // wake a quiet engine to prove there is nothing to read.
    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        if !consumer.current(tx)? {
            return Err(rusqlite::Error::InvalidQuery);
        }
        let idle = consumer.turn(tx)?.idle;
        Ok(idle.map(|i| !i.files.is_empty() || i.new_files))
    })
    .map_err(unavailable)
}

struct Observation {
    action: IdleAction,
    prior: Option<stop::Idle>,
    guard: hook_read::Guard,
}

fn probe(
    ctx: &Live<'_>,
    step: &Step<'_>,
    timeout_ms: u32,
    mode: Mode<'_>,
) -> std::result::Result<Observation, Miss> {
    let clock = step.entry().clock;
    let turn = pin(ctx)?.turn();
    let mut probe = IdleWait::new(clock.started(), timeout_ms, Some(turn));
    let observed = ctx.project_or(
        pin(ctx)?.identity().harness,
        step.prepare(),
        mode,
        Plan::Facts,
        Miss::read,
        |read, _| {
            let facts = read.facts.as_ref().expect("Facts plan");
            let mut action = poll(&mut probe, clock, facts);
            if matches!(mode, Mode::Pending(_)) {
                action = keep_withdrawn(action, facts);
            }
            if matches!(action, IdleAction::Pending { trim: Some(_), .. }) {
                read.recheck()?
            }
            Ok(Observation {
                action,
                prior: read.facts.unwrap().idle,
                guard: read.guard,
            })
        },
    )?;
    ctx.presence()?;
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
    check_policy(ctx, &step)?;
    let mut step = checkout(ctx, step, timeout_ms)?;
    let clock = step.entry().clock;
    let turn = pin(ctx)?.turn();
    let by = clock.started() + u64::from(timeout_ms);
    let scope = scope(ctx)?;
    if clock.now() >= by {
        return timeout(ctx, step);
    }
    let retry_ms = if scope == Some(true) {
        let changed = ctx.book.changed();
        let owner = ctx.bind_owner(unavailable)?;
        let seen = owner.handle().last().ok();
        // A pending inspection cannot authorize a wake. It can trim when
        // both the pending lanes and the durable inventory still match.
        // A tentative Wake is terminal in H. Poll a disposable probe on
        // the pinned turn so the actual machine can decide under claim.
        let observed = match probe(ctx, &step, timeout_ms, Mode::Pending(&owner)) {
            Err(miss) if miss.moved => return step.defer(ctx, wake::LOOK_MS),
            observed => observed?,
        };
        match observed.action {
            IdleAction::Pending { wait, trim: change } => {
                if let Some(next) = change {
                    let prior = observed.prior.ok_or(Refusal::Conflict)?;
                    step.win(ctx)?;
                    trim(ctx, None, prior, next, observed.guard)?;
                } else if let Some(seen) = seen
                    && rests(&owner, &seen, ctx.deadline)
                {
                    step.still_idle(seen.moves(changed));
                }
                wait.retry_ms
            }
            IdleAction::TouchSeen => return timeout(ctx, step),
            IdleAction::Silent => return Err(Refusal::Conflict),
            IdleAction::Wake(_) => return wake::claim(ctx, step, &owner),
        }
    } else {
        step.empty_idle(scope.is_some());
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
        answer: if step.entry().harness == Harness::ClaudeCode {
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
