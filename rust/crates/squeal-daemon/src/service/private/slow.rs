//! One inherited, unbound observation. Only confirmed issue material and the
//! policy machine survive a pause, never a private book, guard or prepared vote.
mod hint;
use super::*;
use crate::{
    consumers::TurnStamp,
    hook_presence::Git,
    observer_data::Original,
    observer_time::Local,
    service::{
        hooks::drive::{SlowObserver, SlowStep},
        unavailable,
    },
    settlement::{self, observer::Issued},
    socket::{self, Lifecycle, Pong, pair::slow::observer::Watch},
    writer,
};
use squeal_store::StoreKind;
use std::io;

struct Issue {
    turn: TurnStamp,
    original: Original,
    issued: Issued,
}

/// First Ready only. The receiver must authenticate and burn this one issue.
/// No receipt, cloned secrets, transfer protocol or fallback on this path.
#[cfg_attr(
    not(test),
    allow(dead_code, reason = "032-227: consumed at first Ready transfer join")
)]
pub(crate) struct Arrival {
    pub(crate) owner: Pong,
    pub(crate) local: Local,
    original: Original,
    issued: Issued,
    state: SlowObserver,
}

impl Arrival {
    /// Consume only once, inside the receiver challenge window.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "032-227: first Ready transfer join")
    )]
    pub(crate) fn freeze(self) -> Result<(Original, Issued, Vec<u8>)> {
        let progress = self.state.freeze(&self.original, self.local)?;
        Ok((self.original, self.issued, progress))
    }
}

struct Pause {
    issue: Issue,
    step: SlowStep,
}

type Progress = ControlFlow<Reply, Box<Pause>>;

impl Packet<'_> {
    fn issue(&self, ctx: &mut Call<'_>, local: &Local, watch: &Watch) -> Result<Progress> {
        let Operation::Admit {
            engine: None,
            prior: Prior::Expected(expected),
        } = self.op
        else {
            return Err(Refusal::Invalid);
        };
        let (consumer, pin) = ctx.pins.as_ref().ok_or(Refusal::NotRegistered)?;
        // compare_prior for Slow requires an existing wait. Here we are the
        // only producer of that record and compare the durable turn instead.
        let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx))
            .map_err(unavailable)?;
        if turn.stamp(None) != *expected || pin.identity().harness != self.hook.harness {
            return Err(Refusal::Conflict);
        }
        let (seed, original) = ctx.slow_private_seed(self.hook, local, &turn)?;
        let guard = ctx.main_guard()?;
        let binding = original.sample().ok_or(Refusal::Unavailable)?;
        watch.check().map_err(unavailable)?;
        let check = watch.clone();
        let (next, issued) = ctx
            .book
            .record_wait_issue(pin, &turn, binding, ctx.deadline, move |tx| {
                Ok(guard.revalidate(tx)? && check.check().is_ok())
            })
            .map_err(|e| match e {
                settlement::Error::Busy => Refusal::Busy,
                settlement::Error::Stale => Refusal::Conflict,
                settlement::Error::RolledBack => Refusal::Failed,
                _ => Refusal::Unavailable,
            })?;
        ctx.advance(next)?;
        let state = seed.recorded(issued.stamp.clone());
        self.advance(
            ctx,
            state,
            Issue {
                turn,
                original,
                issued,
            },
            watch,
        )
    }

    fn advance(
        &self,
        ctx: &mut Call<'_>,
        state: SlowObserver,
        issue: Issue,
        watch: &Watch,
    ) -> Result<Progress> {
        watch.check().map_err(unavailable)?;
        let check = watch.clone();
        let mut pending = Some(issue);
        let step = ctx.history_slow_checked(
            self.hook,
            state,
            || watch.check().is_ok(),
            Some(&mut || {
                let issue = pending.take().ok_or(Refusal::Conflict)?;
                Ok((
                    issue.original.sample().ok_or(Refusal::Unavailable)?,
                    issue.issued,
                ))
            }),
            move || check.check().is_ok(),
        )?;
        match step {
            SlowStep::Done(reply) => Ok(Break(reply)),
            _ => Ok(Continue(Box::new(Pause {
                issue: pending.ok_or(Refusal::Conflict)?,
                step,
            }))),
        }
    }

    fn entry(
        &self,
        end: Instant,
        watch: &Watch,
        drive: impl FnOnce(&mut Call<'_>) -> Result<Progress>,
    ) -> Result<ControlFlow<Output, (Box<Pause>, Instant)>> {
        let by = end.min(Instant::now() + Duration::from_secs(2));
        // 032-229 join: self.admit_step_checked(by, || watch.check().is_err(), drive)
        watch.check().map_err(unavailable)?;
        self.admit_step(by, drive)
    }

    fn ready(&self, end: Instant) -> Result<Option<Pong>> {
        match socket::ping(
            self.scratch,
            end.min(Instant::now() + Duration::from_secs(2)),
        ) {
            Ok(p)
                if p.lifecycle == Lifecycle::Ready
                    && p.incarnation.bytes().all(|b| !b.is_ascii_uppercase()) =>
            {
                Ok(Some(p))
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                ) =>
            {
                Ok(None)
            }
            _ => Err(Refusal::Unavailable),
        }
    }

    /// Re-select after every sleep and after any outside work, including
    /// a non-quiet hint. A failed admission is never retried as a transfer.
    fn wait(
        &self,
        local: &Local,
        watch: &Watch,
        issue: &Issue,
        state: &SlowObserver,
        mut wake: Option<Instant>,
    ) -> Result<Option<Pong>> {
        while let Some(at) = wake {
            watch.sleep_until(at).map_err(unavailable)?;
            if let Some(owner) = self.ready(local.deadline)? {
                return Ok(Some(owner));
            }
            wake = self.quiet(local, issue, state)?;
        }
        watch.check().map_err(unavailable)?;
        self.ready(local.deadline)
    }

    pub(crate) fn slow(
        &self,
        local: Local,
        watch: &Watch,
    ) -> Result<ControlFlow<Output, Box<Arrival>>> {
        let mut outcome =
            self.entry(local.deadline, watch, |ctx| self.issue(ctx, &local, watch))?;
        loop {
            let pause = match outcome {
                Break(output) => return Ok(Break(output)),
                Continue((pause, _)) => pause,
            };
            let Pause { issue, step } = *pause;
            watch.check().map_err(unavailable)?;
            let (state, wake) = match step {
                SlowStep::Done(_) => return Err(Refusal::Failed),
                SlowStep::Delay(state, delay) => (state, Some(Instant::now() + delay)),
                SlowStep::Tree(probe, by) => {
                    let git = Git {
                        scratch: self.scratch,
                        settings: self.settings,
                    };
                    let head = match git.clean_head(by.min(local.deadline)) {
                        Ok(result) => result,
                        Err(e) if e.kind() == io::ErrorKind::TimedOut => None,
                        Err(e) => return Err(unavailable(e)),
                    };
                    (probe.complete(head)?, None)
                }
            };
            if let Some(owner) = self.wait(&local, watch, &issue, &state, wake)? {
                watch.check().map_err(unavailable)?;
                return Ok(Continue(Box::new(Arrival {
                    owner,
                    local,
                    original: issue.original,
                    issued: issue.issued,
                    state,
                })));
            }
            outcome = self.entry(local.deadline, watch, |ctx| {
                self.advance(ctx, state, issue, watch)
            })?;
        }
    }
}

#[cfg(test)]
pub(crate) fn before_effect(run: impl FnOnce() + 'static) {
    crate::service::hooks::drive::Step::before_slow_effect(run);
}
