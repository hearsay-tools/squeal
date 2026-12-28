//! One live call. Event adapters may park policy state, never a service lane.
mod before;
mod boundary;
mod clock;
mod effects;
pub(in crate::service) mod fast;
mod idle;
mod reader;
mod reread;
mod slow;
mod step;
mod trace;

use super::{Book, Live, Result, now, refusal};
use crate::{hook_read, receipts, settlement, socket::Refusal, took};
pub(in crate::service) use clock::Clock;
pub(in crate::service) use effects::*;
pub(in crate::service) use fast::first::recorded::{FirstResume, FirstStep};
use reread::Miss;
pub(in crate::service) use slow::history::*;
use squeal_hooks::{Action, Event, Harness, Hook, Prepare, Reply, stop};
use std::io;
use std::time::{Duration, Instant};
pub(crate) use step::Parked;
pub(in crate::service) use step::*;
#[cfg(test)]
pub(in crate::service) use trace::LINES;

/// What a hook keeps of its 1.8 s to read the recorded results. The read of
/// 46,000 checks takes 0.95 s on a loaded host.
const RECORDED: Duration = Duration::from_millis(1200);

/// How long a vote may wait for the store, also after its hook has ended. It
/// waited up to 1.3 s beside a long write. Each one that waits holds one of the
/// clone's eight request slots (032-569).
pub(super) const VOTE_STORED: Duration = Duration::from_millis(2500);

fn pin<'a>(ctx: &'a Live<'_>) -> Result<&'a receipts::Pin> {
    Ok(&ctx.pins.as_ref().ok_or(Refusal::Conflict)?.1)
}

// Never sleep past a nearer Idle news cutoff. In Claude's final touch
// interval a quarantined writer still gets the ordinary delay, not a spin.
fn parked_delay(news_by: Option<Instant>) -> u32 {
    let now = Instant::now();
    #[cfg(test)]
    let now = crate::service::faults::peer_clock::instant().unwrap_or(now);
    match news_by {
        Some(by) if by > now => (by - now).as_millis().clamp(1, 250) as u32,
        _ => 250,
    }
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
            // The message is out. Without its vote it would be told again.
            let by = Instant::now() + VOTE_STORED;
            ctx.deadline = ctx.deadline.max(by);
            // Slow can start RecordWait after Fast offers the report but before
            // its vote arrives. Wait before consuming the token, never retry it.
            // Without an engine the vote took its turn before its bind.
            let (stop, _step);
            if ctx.history.is_none()
                && hook.agent == "main"
                && matches!(hook.harness, Harness::ClaudeCode | Harness::Codex)
            {
                stop = ctx.book.stop_step(pin(ctx)?).map_err(refusal)?;
                _step = super::native::stop_turn(&stop, by)?;
                ctx.recheck()?;
            }
            let result = ctx
                .book
                .verdict(pin(ctx)?, report, *accepted, now()?, ctx.deadline)?;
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
                    let (wait, news_by) = ctx.book.defer_parked(pin(ctx)?, id).map_err(refusal)?;
                    return Ok(Reply::Pending {
                        wait,
                        retry_ms: parked_delay(news_by),
                    });
                }
                result => result?,
            };
            if let Some(DirectIdle::Tentative { epoch }) = step.entry().direct_idle {
                return ctx.confirm_idle(step, epoch);
            }
            // Before the store-only paths, including a kept start and a silent
            // tool batch. A parked waiter or a ping is not a new use.
            if ctx.history.is_none()
                && matches!(
                    step.prepare().event,
                    Event::Before { .. }
                        | Event::Start { .. }
                        | Event::SubagentStart { .. }
                        | Event::Prompt { .. }
                        | Event::PreInvocation { .. }
                        | Event::PostToolBatch { .. }
                        | Event::PostToolUse
                        | Event::Run
                        | Event::Boundary { .. }
                        | Event::Register
                        | Event::After { .. }
                )
            {
                ctx.engine()?.look_if_missed();
            }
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

/// Retain the original absence across first Stop grace, never a delivery
/// plan, engine projection or reservation.
pub(in crate::service) struct FastState {
    pub machine: stop::Fast,
    pub leaving_at: Option<crate::consumers::LeaveStamp>,
    pub absence: Option<crate::consumers::Absence>,
}

pub(in crate::service) enum State {
    Fast(FastState),
    Slow(stop::Slow),
    AcceptedSlow(stop::Slow, crate::consumers::HandoffStamp),
    Idle(stop::IdleWait),
}

impl State {
    /// Pair an unfinished policy with the actual stamp from its first
    /// accepted observation.
    pub(in crate::service) fn slow(
        machine: stop::Slow,
        stamp: Option<crate::consumers::HandoffStamp>,
    ) -> Result<Self> {
        if machine.accepted_handoff() != stamp.map(|s| s.at() as u64) {
            return Err(Refusal::Conflict);
        }
        Ok(match stamp {
            Some(s) => Self::AcceptedSlow(machine, s),
            None => Self::Slow(machine),
        })
    }

    fn kind(&self, event: &Event) -> Result<receipts::WaitKind> {
        match (event, self) {
            (
                Event::Stop { guarded: false, .. } | Event::SubagentStop { .. } | Event::Settle,
                State::Fast(_),
            ) => Ok(receipts::WaitKind::Fast),
            (
                Event::StopSlow { guarded: false },
                State::Slow(slow) | State::AcceptedSlow(slow, _),
            ) => {
                if !slow.fits(stop::MAX_ASKED_NAMES, stop::MAX_ASKED_BYTES) {
                    return Err(Refusal::TooLarge);
                }
                Ok(receipts::WaitKind::Slow)
            }
            (Event::Wait { .. }, State::Idle(_)) => Ok(receipts::WaitKind::Idle),
            _ => Err(Refusal::Invalid),
        }
    }
}

impl<'a> Live<'a> {
    fn bind_owner(&self, refuse: fn(io::Error) -> Refusal) -> Result<hook_read::Owner<'a>> {
        let engine = self.engine()?;
        hook_read::Owner::bind(self.scratch, engine, self.settings, engine.incarnation())
            .map_err(refuse)
    }

    fn project<T>(
        &self,
        harness: Harness,
        prepare: &Prepare,
        mode: hook_read::Mode<'_>,
        plan: hook_read::Plan<'_>,
        decide: impl FnOnce(hook_read::Step<'_>, Option<i64>) -> io::Result<T>,
    ) -> Result<T> {
        self.project_or(
            harness,
            prepare,
            mode,
            plan,
            crate::service::unavailable,
            decide,
        )
    }

    /// As `project`, for a caller that tells moved evidence from a loss.
    fn project_or<T, E: From<Refusal>>(
        &self,
        harness: Harness,
        prepare: &Prepare,
        mode: hook_read::Mode<'_>,
        plan: hook_read::Plan<'_>,
        refuse: fn(io::Error) -> E,
        decide: impl FnOnce(hook_read::Step<'_>, Option<i64>) -> io::Result<T>,
    ) -> std::result::Result<T, E> {
        let (consumer, receipt) = self.pins.as_ref().ok_or(Refusal::Conflict)?;
        let request = hook_read::Request {
            pin: consumer,
            turn: receipt.turn(),
            harness,
            process: prepare.process.as_ref(),
            command: &prepare.command,
            endpoint: self.history.is_none(),
            at: now()?,
            end: self.deadline,
        };
        project_with(
            self,
            request,
            mode,
            plan,
            refuse,
            #[cfg(test)]
            None,
            |view, _, started| decide(view, started),
        )
    }
}

// Fast needs the mutable call back for settlement, but only after SQL ends.
// Carry the start stamp sampled after Fresh through that same projection.
fn project_with<'a, T, E: From<Refusal>, C: std::ops::Deref<Target = Live<'a>>>(
    ctx: C,
    request: hook_read::Request<'_>,
    mode: hook_read::Mode<'_>,
    plan: hook_read::Plan<'_>,
    refuse: fn(io::Error) -> E,
    #[cfg(test)] history: Option<bool>,
    decide: impl FnOnce(hook_read::Step<'_>, C, Option<i64>) -> io::Result<T>,
) -> std::result::Result<T, E> {
    let scratch = ctx.scratch;
    let read = || {
        request.observe_with(
            scratch,
            mode,
            || {
                let presence = ctx.presence()?;
                let started = presence.started;
                #[cfg(test)]
                let presence = match history {
                    Some(stopped) => crate::context::Presence::down(squeal_presence::Down {
                        stopped,
                        ..Default::default()
                    }),
                    None => presence,
                };
                Ok((presence, (ctx, started)))
            },
            plan,
            |cut, (ctx, started)| decide(cut, ctx, started),
        )
    };
    took::part(took::Part::Reads, read)
        .map_err(refuse)?
        .map_err(E::from)
}

fn observe<T>(
    ctx: &Live<'_>,
    harness: Harness,
    prepare: &Prepare,
    mode: hook_read::Mode<'_>,
    plan: hook_read::Plan<'_>,
    read: impl FnOnce(hook_read::Step<'_>) -> io::Result<T>,
) -> Result<T> {
    let value = ctx.project(harness, prepare, mode, plan, |s, _| read(s))?;
    ctx.presence()?;
    Ok(value)
}
