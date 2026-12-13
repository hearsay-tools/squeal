//! Only a current test-command denial spends before output. A regression is held news.
mod peek;
use super::*;
use crate::{commands, consumers::Slot, hook_view, service::unavailable, writer};
use squeal_hooks::{Answer, ReportId, before::Plan};
use squeal_json::JsString;
use squeal_store::StoreKind;
use std::path::Path;

fn answer(ctx: &Live<'_>, h: Harness, reason: Option<JsString>, report: Option<ReportId>) -> Reply {
    Reply::Answer {
        generation: ctx.pins.as_ref().map(|(c, _)| c.generation().clone()),
        report,
        answer: match h {
            Harness::Pi | Harness::OpenCode => Answer::Reason(reason),
            _ => reason.map_or(Answer::Silent, Answer::Deny),
        },
    }
}

pub(super) fn run(ctx: &mut Live<'_>, mut step: Step<'_>) -> Result<Reply> {
    let h = step.harness();
    let allow = answer(ctx, h, None, None);
    if ctx.pins.is_none() {
        step.finish(ctx)?;
        return Ok(allow);
    }
    let Event::Before { tool, command, cwd } = &step.prepare().event else {
        return Err(Refusal::Invalid);
    };
    let traits = h.traits();
    let edit = traits.edit_tools.iter().any(|name| tool == *name);
    if edit {
        let lease = step.claim(ctx)?;
        return peek::edit(ctx, &step, lease, allow);
    }
    // The packet has no second, trusted session cwd. Never interpret a relative
    // spelling as relative to the registered root (or the daemon process).
    if tool == traits.shell_tool
        && command.is_some()
        && cwd.as_str().is_some_and(|p| Path::new(p).is_absolute())
        && let Some(source) =
            commands::Source::read(ctx.env, ctx.env.root(), h, &step.prepare().event)
        && let Some(resume) = source.plan(|p| match p {
            Plan::Test { resume, .. } => Some(resume),
            _ => None,
        })
    {
        let lease = step.claim(ctx)?;
        return test(ctx, &step, lease, resume, allow);
    }
    if !traits.before_every_call {
        step.finish(ctx)?;
        return Ok(allow);
    }
    let lease = step.claim(ctx)?;
    resume_turn(ctx, lease, allow)
}

fn resume_turn(ctx: &mut Live<'_>, lease: Lease<'_>, allow: Reply) -> Result<Reply> {
    checked(&allow)?;
    // Resume has no result predicate. 103 checks the generation and reads
    // the actual idle/hold/leaving slots under the original receipt turn.
    match lease.immediate(ctx, settlement::Action::Resume, |_| Ok(true))? {
        Applied::Done => Ok(allow),
        Applied::Moved => Err(Refusal::Conflict),
    }
}

fn bind<'a>(ctx: &Live<'a>) -> Result<hook_view::Owner<'a>> {
    hook_view::Owner::bind(
        ctx.scratch,
        ctx.handle,
        ctx.settings,
        ctx.handle.incarnation(),
    )
    .map_err(unavailable)
}

fn test(
    ctx: &mut Live<'_>,
    step: &Step<'_>,
    lease: Lease<'_>,
    resume: bool,
    allow: Reply,
) -> Result<Reply> {
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let available = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        Ok(c.read(tx, Slot::TestCommandDenied)?.stored().is_none())
    })
    .map_err(unavailable)?;
    if available {
        let owner = bind(ctx)?;
        let cut = owner.refresh(ctx.deadline).map_err(unavailable)?;
        let live = ctx.presence()?;
        let request = hook_view::Command {
            session: ctx.env.root(),
            harness: step.harness(),
            event: &step.prepare().event,
        };
        if live.header.is_alive()
            && let Some((denial, guard)) = cut
                .command(c, now()?, step.prepare().process.as_ref(), live, request)
                .map_err(unavailable)?
        {
            let reply = answer(ctx, step.harness(), Some(denial.reason), None);
            checked(&reply)?;
            guard.recheck(&owner).map_err(unavailable)?;
            if !ctx.presence()?.header.is_alive() {
                return Err(Refusal::Unavailable);
            }
            let action = settlement::Action::Deny {
                revision: denial.revision,
                resume: denial.resume,
            };
            return match lease.immediate(ctx, action, move |tx| {
                Ok(guard.revalidate(tx)? && denial.guard.check(tx)?)
            })? {
                Applied::Done => Ok(reply),
                Applied::Moved => Err(Refusal::Conflict),
            };
        }
    }
    if resume {
        resume_turn(ctx, lease, allow)
    } else {
        lease.abandon();
        Ok(allow)
    }
}
