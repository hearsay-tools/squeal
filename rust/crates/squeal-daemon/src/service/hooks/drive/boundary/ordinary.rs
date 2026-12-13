use super::*;
use crate::{
    context,
    delivery::Debt,
    hook_presence::Decision,
    hook_registration::{self, Inputs},
    lifecycle::Open,
};
use squeal_hooks::{Lifecycle, Origin};

pub(super) fn run(ctx: &mut Live<'_>, step: Step<'_>) -> Result<Reply> {
    let p = step.prepare();
    let harness = step.harness();
    let (event, edited) = match &p.event {
        Event::Prompt { interactive: false } if ctx.pins.is_none() => {
            return plain(ctx, Answer::Silent);
        }
        Event::Prompt { .. } | Event::PreInvocation { first: true } | Event::Run => {
            (context::Event::Prompt, false)
        }
        Event::PostToolBatch { edited } | Event::Boundary { edited, .. } => {
            (context::Event::Tool, *edited)
        }
        Event::PostToolUse | Event::PreInvocation { first: false } => (context::Event::Tool, true),
        Event::After { tool, .. } => (
            context::Event::Tool,
            !harness
                .traits()
                .read_only_tools
                .iter()
                .any(|name| tool == *name),
        ),
        _ => return Err(Refusal::Invalid),
    };
    if let Some(history) = &ctx.history {
        // Existing prompts never ensure. Tools and missing interactive prompts
        // only reach history after a suppressed launch. A newly eligible root
        // is not a confirmed skip, and a fresh beat cannot supply a down view.
        match history.decision() {
            Decision::Stopped { .. } => {}
            Decision::Open if event == context::Event::Prompt && ctx.pins.is_some() => {}
            _ => return Err(Refusal::Unavailable),
        }
    }
    let Some((c, _)) = &ctx.pins else {
        // Pi Run supplies the primer separately, unlike an unprimed batch.
        let primed = matches!(p.event, Event::Run | Event::Boundary { primed: true, .. });
        let id = ctx.key.identity();
        let hook = Hook {
            harness,
            session: id.session_id.as_str().into(),
            agent: id.agent_id.as_str().into(),
            action: Lifecycle::Open {
                process: p.process.clone(),
                origin: Origin::InTurn { primed },
            },
        };
        open(ctx, &step, Open::Request(&hook))?;
        return step.collect(ctx, None);
    };
    let c = c.clone();
    let handed = step.handed().then(|| c.generation().clone());
    // This is a branch probe, not the view to be offered. Reset must be
    // able to supersede an outstanding report. Recheck debt in its writer.
    let debt = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        delivery::debt(tx, &c, harness, handed.as_ref())
    })
    .map_err(unavailable)?;
    if debt == Debt::Repeat {
        let renewable = matches!(
            (harness, &p.event),
            (Harness::Pi, Event::Run | Event::Boundary { .. })
                | (
                    Harness::OpenCode,
                    Event::Prompt { interactive: true } | Event::After { .. }
                )
        );
        if p.generation.is_some() && !renewable {
            return Err(Refusal::Conflict);
        }
        // Repeat rechecks this exact generation and still-owed bit under
        // lifecycle exclusion. A paid or replaced pin is a lost decision.
        open(ctx, &step, Open::Repeat(&c))?;
        return step.collect(ctx, p.generation.clone());
    }
    if event == context::Event::Prompt {
        let applied = immediate(ctx, settlement::Action::ResetPrompt, move |tx| {
            Ok(delivery::debt(tx, &c, harness, handed.as_ref())? == debt)
        })?;
        if applied != Applied::Done {
            return Err(Refusal::Conflict);
        }
    }
    news(ctx, step, event, edited)
}

fn open(ctx: &mut Live<'_>, step: &Step<'_>, op: Open<'_>) -> Result<()> {
    let inputs = Inputs {
        scratch: ctx.scratch,
        env: ctx.env,
        presence: ctx.presence()?,
    };
    let guard = ctx.history.as_ref().map(|_| ctx.main_guard()).transpose()?;
    let opened = hook_registration::open_guarded(
        ctx.owner,
        &mut ctx.fence,
        op,
        step.harness(),
        step.prepare().process.as_ref(),
        now()?,
        inputs,
        guard,
        ctx.deadline,
    )?
    .ok_or(Refusal::Conflict)?;
    if opened.kept {
        return Err(Refusal::Conflict);
    }
    ctx.adopt(opened.consumer)
}

fn news(ctx: &mut Live<'_>, step: Step<'_>, event: context::Event, edited: bool) -> Result<Reply> {
    let lease = reserve(ctx)?;
    let (c, pin) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    // Choose from the admission, never from the outcome of an engine read.
    let owner = ctx.history.is_none().then(|| owner(ctx)).transpose()?;
    let mode = match &owner {
        Some(owner) => hook_read::Mode::Fresh(owner),
        None => hook_read::Mode::History(ctx.env),
    };
    let request = hook_read::Request {
        pin: c,
        turn: pin.turn(),
        harness: step.harness(),
        process: step.prepare().process.as_ref(),
        command: &step.prepare().command,
        endpoint: owner.is_some(),
        at: now()?,
        end: ctx.deadline,
    };
    let plan = hook_read::Plan::News(hook_read::News {
        event,
        edited,
        at_revision: None,
        handed: step.handed().then_some(c.generation()),
    });
    let (delta, guard, started) = request
        .observe_with(
            ctx.scratch,
            mode,
            || {
                ctx.presence().map(|p| {
                    let started = p.started;
                    (p, started)
                })
            },
            plan,
            |view, started| {
                view.recheck()?;
                Ok((view.delta.expect("news plan"), view.guard, started))
            },
        )
        .map_err(unavailable)??;
    // A heartbeat may advance, but the same scanned engine must remain
    // live. Live has no rest marker. Missing sides carry no patch and
    // can only accompany independent spoken news.
    if owner.is_some() {
        let current = ctx.presence()?;
        if current.started != started || !current.scanned {
            return Err(Refusal::Unavailable);
        }
    } else {
        ctx.recheck()?;
    }
    if delta.forget_rest || (!delta.missing.is_empty() && delta.prepared.text.is_none()) {
        return Err(Refusal::Unavailable);
    }
    let wait = step
        .needs_policy()
        .then(|| wait_ms(guard.external().policy()))
        .transpose()?;
    let prepared = delta.prepared;
    let answer = step.answer(prepared.text, wait);
    let generation = c.generation().clone();
    if prepared.vote {
        lease.offer(ctx, prepared.bundle, |report| {
            response(generation, Some(report), answer, prepared.pi)
        })
    } else {
        lease.silent(
            ctx,
            prepared.bundle,
            move |tx| guard.revalidate(tx),
            response(generation, None, answer, prepared.pi),
        )
    }
}
