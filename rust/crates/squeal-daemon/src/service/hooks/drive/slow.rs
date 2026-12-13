//! Waiting Stop: record first, park the policy machine, take the idle turn before delivery.
mod observation;
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "032-214: joined by trusted observer dispatch")
)]
pub(super) mod observer;
#[cfg(test)]
mod probe;
mod report;
use super::*;
use crate::{
    consumers::HandoffStamp,
    context,
    hook_read::{self, Mode, Plan},
    hook_view::Owner,
    service::unavailable,
    settlement::Action as Write,
    stop_facts, stop_text,
};
use observation::{handoff, mode, observe};
use squeal_hooks::{
    Answer,
    stop::{Slow, SlowAction},
};
use std::io;

fn answer(ctx: &Live<'_>, answer: Answer) -> Reply {
    Reply::Answer {
        generation: ctx.pins.as_ref().map(|(c, _)| c.generation().clone()),
        report: None,
        answer,
    }
}

fn begin(ctx: &mut Live<'_>, step: &Step<'_>, owner: &Owner<'_>) -> Result<Option<Slow>> {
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
        let c = ctx.pins.as_ref().unwrap().0.clone();
        let check = move |tx: &rusqlite::Transaction<'_>| Ok(c.harness(tx)? == harness);
        #[cfg(test)]
        probe::record();
        if immediate(ctx, Write::RecordWait, check)? != Applied::Done {
            return Err(Refusal::Conflict);
        }
    }
    Ok(machine)
}

pub(super) fn run(ctx: &mut Live<'_>, mut step: Step<'_>) -> Result<Reply> {
    if ctx.pins.is_none()
        || ctx.key.identity().agent_id != "main"
        || matches!(step.prepare().event, Event::StopSlow { guarded: true })
    {
        step.finish(ctx)?;
        return Ok(answer(ctx, Answer::Silent));
    }
    let owner = Owner::bind(
        ctx.scratch,
        ctx.engine()?,
        ctx.settings,
        ctx.engine()?.incarnation(),
    )
    .map_err(unavailable)?;
    let (mut machine, mut accepted) = match step.take_slow()? {
        Some(state) => state,
        None => {
            let Some(machine) = begin(ctx, &step, &owner)? else {
                step.finish(ctx)?;
                return Ok(answer(ctx, Answer::Silent));
            };
            (machine, None)
        }
    };
    let clock = step.clock();
    let harness = step.harness();
    let retry = loop {
        let mode = mode(ctx, &owner)?;
        let next = observe(ctx, harness, step.prepare(), mode, Plan::Facts, |s| {
            observer::check_policy(&s, step.slow_policy())?;
            decide(
                s,
                &mut machine,
                &mut accepted,
                clock,
                step.clean_head().flatten(),
                mode,
            )
        })?;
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
            Next::Request { tests, lint, by } => {
                if !machine.fits(stop::MAX_ASKED_NAMES, stop::MAX_ASKED_BYTES) {
                    return Err(Refusal::TooLarge);
                }
                step.win(ctx)?;
                #[cfg(test)]
                probe::effect();
                // No SQL across a request. Check the original nonce once more
                // after winning cancellation, immediately before dispatch.
                if accepted.is_none() || handoff(ctx)? != accepted {
                    return Ok(answer(ctx, Answer::Silent));
                }
                let end = clock.by(by).min(ctx.deadline);
                request(ctx, &tests, &lint, end)?;
                // The next poll observes actual outcomes, not the queue count.
                break 1;
            }
            Next::Take(hold) => {
                let prepare = step.prepare().clone();
                step.finish(ctx)?;
                #[cfg(test)]
                probe::effect();
                return report::take(
                    ctx,
                    Mode::Fresh(&owner),
                    harness,
                    &prepare,
                    *hold,
                    report::commit,
                );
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
    let next = match tentative.poll(clock.now(), &view, &required) {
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
            return Ok(Next::Pending(1));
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
            return Ok(Next::Take(Box::new(report::Hold {
                holds: view.holds,
                handoff: view.handoff_ms.ok_or(io::ErrorKind::InvalidData)?,
                revision: hold.revision,
                fallback,
                news,
                guard: s.guard,
            })));
        }
    };
    if moved(&s)? {
        return Ok(Next::Pending(1));
    }
    if accepted.is_none() && tentative.accepted_handoff().is_some() {
        *accepted = Some(observed.ok_or(io::ErrorKind::InvalidData)?);
    }
    *machine = tentative;
    Ok(next)
}

fn moved(s: &hook_read::Step<'_>) -> io::Result<bool> {
    #[cfg(test)]
    probe::check(s);
    Ok(s.movement()?.is_some())
}

fn request(ctx: &Live<'_>, tests: &[String], lint: &[String], end: Instant) -> Result<()> {
    if !lint.is_empty() {
        request_lint_groups(ctx, lint, end);
    }
    if !tests.is_empty() && Instant::now() < end {
        let names = tests.iter().map(String::as_str).collect::<Vec<_>>();
        #[cfg(test)]
        probe::request();
        ctx.engine()?
            .request_groups(&names, end)
            .map_err(unavailable)?;
    }
    ctx.recheck()
}

// Wave 9: dispatch these names to the lint producer under the same deadline.
// Until then leave the observed checks open; never send them to the test owner.
fn request_lint_groups(_ctx: &Live<'_>, _groups: &[String], _end: Instant) {}
