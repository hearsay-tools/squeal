//! Waiting Stop: record first, park the policy machine, take the idle turn before delivery.
mod admission;
pub(super) mod history;
mod observation;
#[cfg(test)]
mod probe;
mod report;
use super::*;
use crate::{
    consumers::{HandoffStamp, TurnStamp},
    context,
    hook_read::Owner,
    hook_read::{self, Mode, Plan},
    registration::GroupPin,
    service::unavailable,
    settlement::Action as Write,
    stop_facts, stop_text,
};
use observation::{handoff, mode};
use squeal_hooks::{
    Answer,
    stop::{Slow, SlowAction},
};
use std::{
    io, thread,
    time::{Duration, Instant},
};

/// How long one poll at most starts to ask again while the engine takes in an edit.
const SETTLES: Duration = Duration::from_secs(1);
const AGAIN: Duration = Duration::from_millis(10);

fn answer(ctx: &Live<'_>, answer: Answer) -> Reply {
    Reply::Answer {
        generation: ctx.pins.as_ref().map(|(c, _)| c.generation().clone()),
        report: None,
        answer,
    }
}

pub(super) fn run(ctx: &mut Live<'_>, step: Step<'_>) -> Result<Reply> {
    run_with_turn(ctx, step, None)
}

fn run_with_turn(
    ctx: &mut Live<'_>,
    mut step: Step<'_>,
    original: Option<TurnStamp>,
) -> Result<Reply> {
    if ctx.pins.is_none()
        || ctx.key.identity().agent_id != "main"
        || matches!(step.prepare().event, Event::StopSlow { guarded: true })
    {
        step.finish(ctx)?;
        return Ok(answer(ctx, Answer::Silent));
    }
    let owner = ctx.bind_owner(unavailable)?;
    let (mut machine, mut accepted) = match step.take_slow()? {
        Some(state) => state,
        None => {
            let Some(machine) = admission::begin(ctx, &mut step, &owner, original)? else {
                step.finish(ctx)?;
                return Ok(answer(ctx, Answer::Silent));
            };
            (machine, None)
        }
    };
    let clock = step.entry().clock;
    let harness = step.entry().harness;
    // Asking again takes no time that the wait for the groups does not have.
    let deadline = ctx.deadline;
    let groups_by = deadline.min(clock.by(machine.groups_until(clock.now())));
    let settled_by = groups_by.min(Instant::now() + SETTLES);
    let retry = loop {
        let mode = mode(ctx, &owner)?;
        let read = |s: hook_read::Step<'_>, _| {
            history::check_policy(&s, step.entry().policy_digest)?;
            decide(
                s,
                &mut machine,
                &mut accepted,
                clock,
                step.clean_head().flatten(),
                mode,
            )
        };
        let p = step.prepare();
        let next = ctx.project_or(harness, p, mode, Plan::Facts, Miss::news, read);
        ctx.deadline = deadline;
        let next = match next {
            Ok(next) => next,
            // The engine went on during the read, as when its next run starts.
            // `decide` kept nothing of it: the same wait polls again.
            Err(miss) if miss.moved => break 1,
            // An edit during the read. The client gives a refused Stop up, so
            // ask again here, with the evidence chosen anew. Nothing was kept
            // of this read either.
            Err(miss) if miss.refusal == Refusal::Busy && Instant::now() + AGAIN < settled_by => {
                thread::sleep(AGAIN);
                ctx.recheck()?;
                // The engine can hold the next read until its deadline. On a
                // slow machine it needs more than `SETTLES` for the edit.
                ctx.deadline = groups_by;
                continue;
            }
            Err(miss) => return Err(miss.refusal),
        };
        ctx.presence()?;
        match next {
            Next::RecheckAbsence if handoff(ctx)?.is_some() => break 1,
            Next::Silent(_) | Next::RecheckAbsence => {
                step.finish(ctx)?;
                return Ok(answer(ctx, Answer::Silent));
            }
            Next::Pending(ms) => break ms,
            Next::Tree(by) => {
                let head =
                    stop_facts::clean_head(ctx.scratch, ctx.env, clock.by(by).min(ctx.deadline));
                step.cache_head(head)?;
                ctx.recheck()?;
            }
            Next::Request {
                tests,
                lint,
                by,
                policy,
            } => {
                if !machine.fits(stop::MAX_ASKED_NAMES, stop::MAX_ASKED_BYTES) {
                    return Err(Refusal::TooLarge);
                }
                step.win(ctx)?;
                #[cfg(test)]
                probe::effect();
                // No SQL across a request. Check the original nonce once more
                // after winning cancellation, immediately before dispatch.
                let Some(stamp) = accepted else {
                    return Ok(answer(ctx, Answer::Silent));
                };
                if handoff(ctx)? != Some(stamp) {
                    return Ok(answer(ctx, Answer::Silent));
                }
                let end = clock.by(by).min(ctx.deadline);
                let again_by = end.min(settled_by);
                let pin = GroupPin {
                    consumer: ctx.pins.as_ref().ok_or(Refusal::Conflict)?.0.clone(),
                    handoff: stamp,
                    policy: *policy,
                };
                request(ctx, &tests, &lint, (end, again_by), pin)?;
                // The next poll observes actual outcomes, not the queue count.
                break 1;
            }
            Next::Take(hold) => {
                let prepare = step.prepare().clone();
                step.finish(ctx)?;
                #[cfg(test)]
                probe::effect();
                let mode = match mode {
                    Mode::RecordedStop(_) => mode,
                    _ => Mode::Fresh(&owner),
                };
                return report::take(ctx, mode, harness, &prepare, *hold, || true);
            }
        }
    };
    step.pending(ctx, State::slow(machine, accepted)?, retry)
}

enum Next {
    RecheckAbsence,
    Silent(Box<hook_read::Guard>),
    Pending(u32),
    Tree(u64),
    Request {
        tests: Vec<String>,
        lint: Vec<String>,
        by: u64,
        policy: Box<squeal_policy::LoadedPolicy>,
    },
    Take(Box<report::Hold>),
}

fn decide(
    s: hook_read::Step<'_>,
    machine: &mut Slow,
    accepted: &mut Option<HandoffStamp>,
    clock: Clock,
    head: Option<&str>,
    mode: Mode<'_>,
) -> io::Result<Next> {
    let facts = s.facts.as_ref().unwrap();
    let view = facts.view(head);
    let required = facts.required();
    if !facts.fast.recorded {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let observed = facts.guard.handoff();
    if accepted.is_some() && *accepted != observed {
        // H already rejects a changed timestamp. A new End in the same
        // millisecond is just as terminal, even with identical idle bytes.
        return Ok(Next::Silent(Box::new(s.guard)));
    }
    if matches!(mode, Mode::History(_)) && view.handoff_ms.is_some() {
        return Ok(Next::Pending(1)); // handoff raced the precheck; acquire live evidence
    }
    if matches!(mode, Mode::Pending(_)) {
        // The observation, not the routing hint, must prove the whole open set.
        let files = facts.files();
        if facts.open_files().is_empty() || !facts.open_files().iter().all(|id| files[id].queued) {
            // The flight changed after routing. No action has been selected;
            // ask the host to poll again on the original token's budget.
            return Ok(Next::Pending(1));
        }
    }
    // Even Pending can accept a handoff, start clocks or remember names.
    // Never install those changes (or a terminal decision) on a torn read.
    let mut tentative = machine.clone();
    let action = tentative.poll(clock.now(), &view, &required);
    // Silent and TakeTurn have their own final checks below. Validate the
    // continuing actions before committing progress or moving the policy.
    if matches!(
        action,
        SlowAction::Pending(_) | SlowAction::ReadTree { .. } | SlowAction::Request { .. }
    ) {
        if moved(&s)? {
            return Ok(Next::Pending(1));
        }
        if accepted.is_none() && tentative.accepted_handoff().is_some() {
            *accepted = Some(observed.ok_or(io::ErrorKind::InvalidData)?);
        }
        *machine = tentative;
    }
    Ok(match action {
        SlowAction::Silent => {
            if !moved(&s)? {
                return Ok(Next::Silent(Box::new(s.guard)));
            }
            // Live startup can publish inventory at the handoff deadline.
            // History needs the full guard again, even for a silent burn.
            if !matches!(mode, Mode::RecordedStop(_))
                && machine.accepted_handoff().is_none()
                && view.handoff_ms.is_none()
            {
                return Ok(Next::RecheckAbsence);
            }
            Next::Pending(1)
        }
        SlowAction::Pending(p) => Next::Pending(p.retry_ms),
        SlowAction::ReadTree { by_ms } => Next::Tree(by_ms),
        SlowAction::Request { groups, by_ms } => {
            let (tests, lint) = groups
                .into_iter()
                .map(str::to_owned)
                .partition(|g| required.tests.contains(&g.as_str()));
            Next::Request {
                tests,
                lint,
                by: by_ms,
                policy: Box::new(s.guard.into_policy()),
            }
        }
        SlowAction::TakeTurn(hold) => {
            // Decided::finish consumes the decision. Render the exact fallback
            // for admission too, from these same paired inputs, never a reread.
            let render = || {
                stop_text::slow(&hold, facts, &s.status, s.display, &s.untold)
                    .map_err(io::Error::other)
            };
            let fallback = render()?.finish(None);
            let news = (facts.fresh || facts.recorded.is_some())
                .then(render)
                .transpose()?;
            if moved(&s)? {
                return Ok(Next::Pending(1));
            }
            // The guard carries this same nonce into TakeHold's transaction.
            Next::Take(Box::new(report::Hold {
                holds: view.holds,
                handoff: view.handoff_ms.ok_or(io::ErrorKind::InvalidData)?,
                revision: hold.revision,
                fallback,
                news,
                guard: s.guard,
            }))
        }
    })
}

fn moved(s: &hook_read::Step<'_>) -> io::Result<bool> {
    #[cfg(test)]
    probe::check(s);
    Ok(s.movement()?.is_some())
}

fn request(
    ctx: &Live<'_>,
    tests: &[String],
    lint: &[String],
    (end, again_by): (Instant, Instant),
    pin: GroupPin,
) -> Result<()> {
    if (!tests.is_empty() || !lint.is_empty()) && Instant::now() < end {
        let names = tests
            .iter()
            .chain(lint)
            .map(String::as_str)
            .collect::<Vec<_>>();
        #[cfg(test)]
        probe::request();
        // An engine that takes in an edit refuses all names and queues none.
        // The same request may ask again: the engine compares its handoff and
        // its policy each time.
        loop {
            let asked = ctx
                .engine()?
                .dispatch_groups(&names, end, Some(pin.clone()));
            match asked.map_err(unavailable) {
                Err(Refusal::Busy)
                    if Instant::now() + AGAIN < again_by && handoff(ctx)? == Some(pin.handoff) =>
                {
                    thread::sleep(AGAIN);
                    ctx.recheck()?;
                }
                asked => {
                    asked?;
                    break;
                }
            }
        }
    }
    ctx.recheck()
}
