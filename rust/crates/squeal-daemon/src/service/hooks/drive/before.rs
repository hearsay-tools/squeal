//! Only a current test-command denial spends before output. A regression is held news.
mod peek;
use super::*;
use crate::{commands, consumers::Slot, hook_read, service::unavailable, writer};
use squeal_hooks::{Answer, ReportId, before::Plan};
use squeal_json::JsString;
use squeal_store::StoreKind;
use squeal_text::views::TestFileRef;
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

pub(super) fn run(ctx: &mut Live<'_>, step: Step<'_>) -> Result<Reply> {
    let h = step.entry().harness;
    let tool = match &step.prepare().event {
        Event::Before { tool, .. } => Some(tool.clone()),
        _ => None,
    };
    let reply = drive_step(
        ctx,
        step,
        #[cfg(test)]
        |_| {},
    );
    // A denied tool cannot edit. In particular, never change a slot guarded
    // by the failure receipt that Before has just handed to the harness.
    if matches!(
        &reply,
        Ok(Reply::Answer {
            report: None,
            answer: Answer::Silent | Answer::Reason(None),
            ..
        } | Reply::PiAnswer {
            report: None,
            answer: Answer::Reason(None),
            ..
        })
    )
        && let Some(tool) = tool
    {
        reader::note_writer(ctx, &tool, h);
    }
    reply
}

#[cfg(test)]
impl<'a> Step<'a> {
    pub(in crate::service) fn before_fixture(
        self,
        ctx: &mut Live<'a>,
        reserved: impl FnOnce(Result<()>),
    ) -> Result<Reply> {
        drive_step(ctx, self, reserved)
    }
}

fn drive_step(
    ctx: &mut Live<'_>,
    mut step: Step<'_>,
    #[cfg(test)] reserved: impl FnOnce(Result<()>),
) -> Result<Reply> {
    let h = step.entry().harness;
    let allow = answer(ctx, h, None, None);
    if ctx.pins.is_none() {
        step.finish(ctx)?;
        return Ok(allow);
    }
    step.win(ctx)?;
    let Event::Before {
        tool,
        command,
        cwd,
        stays,
    } = &step.prepare().event
    else {
        return Err(Refusal::Invalid);
    };
    reader::before(ctx, tool, *stays, h)?;
    let traits = h.traits();
    let edit = traits.edit_tools.iter().any(|name| tool == *name);
    if edit {
        let lease = reserve(ctx)?;
        return peek::edit(ctx, &step, lease, allow);
    }
    // The packet has no second, trusted session cwd. Never interpret a relative
    // spelling as relative to the registered root (or the daemon process).
    // A checked history call cannot prove a command current. Take the
    // ordinary miss path without even resolving the command or its cwd.
    if ctx.history.is_none()
        && tool == traits.shell_tool
        && command.is_some()
        && cwd.as_str().is_some_and(|p| Path::new(p).is_absolute())
        && let Some(source) =
            commands::Source::read(ctx.env, ctx.env.root(), h, &step.prepare().event)
        && let Some(resume) = source.plan(|p| match p {
            Plan::Test { resume, .. } => Some(resume),
            _ => None,
        })
    {
        let lease = reserve(ctx);
        #[cfg(test)]
        reserved(lease.as_ref().map(|_| ()).map_err(|e| *e));
        return test_command(ctx, &step, lease?, &source, resume, allow);
    }
    if !traits.before_every_call {
        return Ok(allow);
    }
    let lease = reserve(ctx)?;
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

fn test_command(
    ctx: &mut Live<'_>,
    step: &Step<'_>,
    lease: Lease<'_>,
    source: &commands::Source<'_>,
    resume: bool,
    allow: Reply,
) -> Result<Reply> {
    let (c, _) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    let available = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        Ok(c.read(tx, Slot::TestCommandDenied)?.stored().is_none())
    })
    .map_err(unavailable)?;
    if available && !pending(ctx, source)? {
        let owner = ctx.bind_owner(unavailable)?;
        let cut = owner.fresh(ctx.deadline).map_err(unavailable)?;
        let live = ctx.presence()?;
        let request = hook_read::Command {
            session: ctx.env.root(),
            harness: step.entry().harness,
            event: &step.prepare().event,
        };
        // An out-of-Git producer may have moved after Fresh. Losing that
        // comparison is a pytest miss, not permission to spend the slot.
        let miss = |e: &std::io::Error| {
            e.kind() == std::io::ErrorKind::WouldBlock
                && source.plan(|p| match p {
                    Plan::Test { request, .. } => Some(matches!(
                        request.command(),
                        squeal_hooks::before::Command::Pytest { .. }
                    )),
                    _ => None,
                }) == Some(true)
        };
        if live.header.is_alive()
            && let Some((denial, guard)) = cut
                .command(c, now()?, step.prepare().process.as_ref(), live, request)
                .or_else(|e| if miss(&e) { Ok(None) } else { Err(e) })
                .map_err(unavailable)?
        {
            let reply = answer(ctx, step.entry().harness, Some(denial.reason), None);
            checked(&reply)?;
            if let Err(e) = guard.recheck(&owner) {
                if miss(&e) {
                    return allow_command(ctx, lease, resume, allow);
                }
                return Err(unavailable(e));
            }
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
    allow_command(ctx, lease, resume, allow)
}
fn allow_command(
    ctx: &mut Live<'_>,
    lease: Lease<'_>,
    resume: bool,
    allow: Reply,
) -> Result<Reply> {
    if resume {
        resume_turn(ctx, lease, allow)
    } else {
        lease.abandon();
        Ok(allow)
    }
}

// A full reconciliation can wait behind a running test. Inspection can rule
// out a spend on a pending selection, never prove the remaining answers.
fn pending(ctx: &Live<'_>, source: &commands::Source<'_>) -> Result<bool> {
    match ctx.engine()?.last() {
        // A registered engine can still be waiting for its first publication.
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(true),
        Err(e) => return Err(unavailable(e)),
        Ok(last) if !last.running => return Ok(false),
        Ok(_) => (),
    }
    let status = ctx
        .engine()?
        .hook_status(ctx.deadline)
        .map_err(unavailable)?;
    let files: Vec<_> = status
        .files
        .iter()
        .map(|f| TestFileRef {
            project: f.project.as_str().into(),
            path: f.path.as_str().into(),
        })
        .collect();
    Ok(source
        .select(&files, status.omitted, &status.filters_from, ctx.deadline)
        .is_none_or(|selection| {
            selection
                .indices()
                .iter()
                .any(|&i| status.files[i].phase != Some(squeal_scheduler::Phase::Settled))
        }))
}
