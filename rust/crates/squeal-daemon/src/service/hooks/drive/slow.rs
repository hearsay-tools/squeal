//! Waiting Stop: record first, park the policy machine, take the idle turn before delivery.
#[cfg(test)]
mod probe;
mod report;
use super::*;
use crate::{
    context,
    hook_read::{self, Mode, Plan},
    hook_view::Owner,
    service::unavailable,
    settlement::Action as Write,
    stop_facts, stop_text, writer,
};
use squeal_hooks::{
    Answer,
    stop::{Slow, SlowAction},
};
use squeal_scheduler::Phase;
use squeal_store::StoreKind;
use std::io;

fn answer(ctx: &Live<'_>, answer: Answer) -> Reply {
    Reply::Answer {
        generation: ctx.pins.as_ref().map(|(c, _)| c.generation().clone()),
        report: None,
        answer,
    }
}

fn observe<T>(
    ctx: &Live<'_>,
    harness: Harness,
    prepare: &Prepare,
    mode: Mode<'_>,
    plan: Plan<'_>,
    read: impl FnOnce(hook_read::Step<'_>) -> io::Result<T>,
) -> Result<T> {
    let (consumer, pin) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let req = hook_read::Request {
        pin: consumer,
        turn: pin.turn(),
        harness,
        process: prepare.process.as_ref(),
        at: now()?,
        end: ctx.deadline,
        command: &prepare.command,
        endpoint: true,
    };
    let value = req
        .observe_with(
            ctx.scratch,
            mode,
            || ctx.presence().map(|p| (p, ())),
            plan,
            |s, ()| read(s),
        )
        .map_err(unavailable)??;
    ctx.presence()?;
    Ok(value)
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
    let mut initial = None;
    if step.state_mut().is_none() {
        initial = begin(ctx, &step, &owner)?;
        if initial.is_none() {
            step.finish(ctx)?;
            return Ok(answer(ctx, Answer::Silent));
        }
    }
    let clock = step.clock();
    let harness = step.harness();
    let prepare = step.prepare().clone();
    let retry = loop {
        let head = step.clean_head().flatten().map(str::to_owned);
        let machine = match step.state_mut() {
            Some(State::Slow(s)) => s,
            Some(_) => return Err(Refusal::Invalid),
            None => initial.as_mut().unwrap(),
        };
        let mode = mode(ctx, &owner)?;
        let next = observe(ctx, harness, &prepare, mode, Plan::Facts, |s| {
            decide(s, machine, clock, head.as_deref(), mode)
        })?;
        match next {
            Next::RecheckAbsence if stamped(ctx)? => break 1,
            Next::Silent | Next::RecheckAbsence => {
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
                if !machine.fits(1024, 256 * 1024) {
                    return Err(Refusal::TooLarge);
                }
                step.win(ctx)?;
                let end = clock.by(by).min(ctx.deadline);
                request(ctx, &tests, &lint, end)?;
                // The next poll observes actual outcomes, not the queue count.
                break 1;
            }
            Next::Take(hold) => {
                step.finish(ctx)?;
                return report::take(ctx, &owner, harness, &prepare, *hold);
            }
        }
    };
    match initial {
        Some(machine) => step.pending(ctx, State::Slow(machine), retry),
        None => step.defer(ctx, retry),
    }
}

fn stamped(ctx: &Live<'_>) -> Result<bool> {
    let c = &ctx.pins.as_ref().unwrap().0;
    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        Ok(c.handoff_stamp(tx)?.is_some())
    })
    .map_err(unavailable)
}

// Avoid competing with the fast entry's refresh before handoff. A JS flight
// can delay a refresh until after the group budget: inspect it instead.
fn mode<'a>(ctx: &Live<'_>, owner: &'a Owner<'_>) -> Result<Mode<'a>> {
    if !stamped(ctx)? {
        return Ok(Mode::History(owner.environment()));
    }
    // Inspection demotes every result. Use it only when every required file
    // is actually pending. A settled sibling needs a fresh proof (032-136).
    let evidence = owner.inspect(ctx.deadline).map_err(unavailable)?;
    let mut required = evidence.files.iter().filter(|f| f.required).peekable();
    if required.peek().is_some()
        && required.all(|f| matches!(f.phase, Some(Phase::Queued | Phase::Running(_))))
    {
        Ok(Mode::Pending(owner))
    } else {
        Ok(Mode::Fresh(owner))
    }
}

enum Next {
    RecheckAbsence,
    Silent,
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
        SlowAction::Silent => Next::Silent,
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
            let news = facts.fresh.then(render).transpose()?;
            if moved(&s)? {
                return Ok(Next::Pending(1));
            }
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
        // Startup can publish an inventory as the original handoff window
        // expires. No result can change a terminal no-handoff decision.
        // Check for a raced End, but do not park just for unrelated movement.
        if matches!(next, Next::Silent)
            && machine.accepted_handoff().is_none()
            && view.handoff_ms.is_none()
        {
            return Ok(Next::RecheckAbsence);
        }
        return Ok(Next::Pending(1));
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
