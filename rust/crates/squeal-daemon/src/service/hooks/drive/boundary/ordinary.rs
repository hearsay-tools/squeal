use super::*;
use crate::{
    context,
    delivery::Debt,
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
    let opened = hook_registration::open(
        ctx.owner,
        &mut ctx.fence,
        op,
        step.harness(),
        step.prepare().process.as_ref(),
        now()?,
        inputs,
        ctx.deadline,
    )?
    .ok_or(Refusal::Conflict)?;
    if opened.kept {
        return Err(Refusal::Conflict);
    }
    ctx.adopt(opened.consumer)
}

fn news(
    _ctx: &mut Live<'_>,
    _step: Step<'_>,
    _event: context::Event,
    _edited: bool,
) -> Result<Reply> {
    Err(Refusal::Unavailable)
}
