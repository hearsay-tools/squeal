//! One live call. Event adapters may park policy state, never a service lane.
mod before;
mod boundary;
mod effects;
pub(in crate::service) mod fast;
mod idle;
mod slow;
mod step;

use super::{Book, Live, Result, now, refusal};
use crate::{receipts, settlement, socket::Refusal};
pub(in crate::service) use effects::*;
pub(super) use fast::Absent;
#[allow(
    unused_imports,
    reason = "032-231: pending private and peer dispatch joins"
)]
pub(in crate::service) use fast::first::recorded::{FirstResume, FirstStep};
use squeal_hooks::{Action, Event, Harness, Hook, Prepare, Reply, stop};
use std::time::{Duration, Instant};
pub(crate) use step::Parked;
pub(in crate::service) use step::*;

fn pin<'a>(ctx: &'a Live<'_>) -> Result<&'a receipts::Pin> {
    Ok(&ctx.pins.as_ref().ok_or(Refusal::Conflict)?.1)
}

pub(in crate::service) fn drive(ctx: &mut Live<'_>, hook: &Hook) -> Result<Reply> {
    match &hook.action {
        Action::Poll(id) | Action::Cancel(id) if ctx.pins.is_none() => fast::control(ctx, hook, id),
        Action::Verdict { report, accepted } => {
            let reply = Reply::Verdict {
                report: report.clone(),
                accepted: *accepted,
            };
            checked(&reply)?;
            ctx.recheck()?;
            let result = ctx
                .book
                .verdict(pin(ctx)?, report, *accepted, now()?, ctx.deadline)
                .map_err(failure)?;
            if let Some(settled) = result {
                committed(ctx, settled)?;
            }
            Ok(reply)
        }
        Action::Cancel(id) => {
            let reply = Reply::Cancelled(id.clone());
            checked(&reply)?;
            ctx.recheck()?;
            ctx.book.cancel(pin(ctx)?, id).map_err(refusal)?;
            Ok(reply)
        }
        Action::Poll(_)
        | Action::Prepare(_)
        | Action::PrepareHanded(_)
        | Action::PrepareKept(_) => {
            let step = match Step::take(ctx, hook) {
                Err(Refusal::Busy) if let Action::Poll(id) = &hook.action => {
                    let wait = ctx.book.defer_parked_slow(pin(ctx)?, id).map_err(refusal)?;
                    return Ok(Reply::Pending {
                        wait,
                        retry_ms: 250,
                    });
                }
                result => result?,
            };
            match step.prepare().event {
                Event::Before { .. } => before::run(ctx, step),
                Event::Stop { guarded: false, .. } | Event::SubagentStop { .. } | Event::Settle => {
                    fast::run(ctx, step)
                }
                Event::StopSlow { .. } => slow::run(ctx, step),
                Event::Interrupt
                | Event::EndTurn { .. }
                | Event::Stop { guarded: true, .. }
                | Event::Wait { .. } => idle::run(ctx, step),
                Event::Start { .. }
                | Event::SubagentStart { .. }
                | Event::Prompt { .. }
                | Event::PreInvocation { .. }
                | Event::PostToolBatch { .. }
                | Event::PostToolUse
                | Event::Run
                | Event::Boundary { .. }
                | Event::Register
                | Event::After { .. }
                | Event::Ping => boundary::run(ctx, step),
            }
        }
    }
}
