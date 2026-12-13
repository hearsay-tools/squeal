//! One Claude Wait observation for the Ready service's unbound table. The
//! checkout owns the original literal settings and Prepare, not a receipt.
use super::*;
use crate::socket::native::{Route as Target, Stamp};
pub(super) use drive::digest;
use drive::{Clock, Step};
use squeal_hooks::Event;
use squeal_policy::{POLICY_FILE, load_policy};
use std::ops::ControlFlow::{Break, Continue};
use std::time::Duration;

pub(in crate::service) struct IdleEntry {
    stamp: Stamp,
    clock: Clock,
    expiry: Instant,
}

pub(in crate::service) struct IdleResume {
    entry: IdleEntry,
    epoch: String,
    policy: [u8; 32],
}

impl IdleResume {
    pub(in crate::service) fn retention(&self) -> Result<usize> {
        // Both strings are locally copied fixed-width tokens. Leave is forbidden.
        size_of::<Self>()
            .checked_add(self.epoch.capacity())
            .and_then(|n| n.checked_add(self.entry.stamp.generation.0.capacity()))
            .ok_or(Refusal::TooLarge)
    }
}

pub(in crate::service) enum IdleInput {
    Expected(IdleEntry),
    Resume(IdleResume),
}

impl IdleInput {
    /// Call once before reserving 213 capacity. The last two seconds are
    /// for the timeout touch, never a news claim or a fresh wait budget.
    pub(in crate::service) fn expected(hook: &Hook, stamp: &Stamp) -> Result<Self> {
        let Action::Prepare(p) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        if hook.harness != Harness::ClaudeCode
            || hook.agent != "main"
            || !matches!(p.event, Event::Wait { .. })
            || stamp.leave.is_some()
        {
            return Err(Refusal::Invalid);
        }
        let (clock, expiry) = Clock::idle(p)?;
        Ok(Self::Expected(IdleEntry {
            stamp: stamp.clone(),
            clock,
            expiry,
        }))
    }

    pub(in crate::service) fn expiry(&self) -> Instant {
        match self {
            Self::Expected(e) => e.expiry,
            Self::Resume(r) => r.entry.expiry,
        }
    }
}

// A quiet poll needs the same bounded policy as the projection. It does
// not need HEAD, process probes, command records or a fresh engine view.
pub(super) fn policy(ctx: &Call<'_>) -> Result<[u8; 32]> {
    let root = ctx.env.root();
    match root.join(POLICY_FILE).symlink_metadata() {
        Ok(m) if m.is_file() && m.len() <= 1 << 20 => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        _ => return Err(Refusal::Unavailable),
    }
    Ok(digest(&load_policy(root)))
}

impl IdleEntry {
    fn admit<'a>(
        &self,
        ctx: &mut Call<'a>,
        hook: &Hook,
        expected: Option<[u8; 32]>,
    ) -> Result<(Step<'a>, [u8; 32])> {
        let mut step = Step::resume_unbound(ctx, hook, self.clock, self.expiry)?;
        let loaded = policy(ctx)?;
        if expected.is_some_and(|p| p != loaded) {
            return Err(Refusal::Conflict);
        }
        step.bind_policy(loaded);
        self.compare(ctx, hook)?;
        Ok((step, loaded))
    }

    fn compare(&self, ctx: &Call<'_>, hook: &Hook) -> Result<()> {
        let (c, pin) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
        ctx.recheck()?;
        let prior = crate::socket::native::Prior::Expected(self.stamp.clone());
        writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            consumers::compare_prior(tx, &ctx.key, Some(c), hook, &prior)
        })
        .map_err(|_| Refusal::Conflict)?;
        ctx.book.quiescent(pin).map_err(refusal)?;
        ctx.recheck()
    }
}

impl Service {
    /// Caller supplies 223's fresh selection and a synchronous checkout win.
    /// Continue: park only after this Call has returned. Break: already encoded,
    /// including any engine Pending. Drop checkout; never re-enter this table.
    pub(in crate::service) fn peer_idle_step<O: observations::Output>(
        &self,
        settings: &Settings,
        hook: &Hook,
        input: IdleInput,
        engine: Option<&str>,
        end: Instant,
        output: &mut O,
    ) -> Result<observations::Outcome<IdleResume, O::Delay>> {
        let end = end.min(input.expiry());
        let (entry, prior) = match input {
            IdleInput::Expected(e) => (e, None),
            IdleInput::Resume(r) => (r.entry, Some((r.epoch, r.policy))),
        };
        let expected = prior.as_ref().map(|(_, p)| *p);
        if let Some(id) = engine {
            return self
                .event_encoded(&settings.root, id, Some(settings), hook, end, |ctx| {
                    let (step, _) = entry.admit(ctx, hook, expected)?;
                    if !output.win() {
                        return Err(Refusal::Conflict);
                    }
                    entry.compare(ctx, hook)?;
                    let answer = ctx.resume_idle(step)?;
                    let value = output.answer(Target::Engine(id.into()), answer)?;
                    entry.compare(ctx, hook)?;
                    Ok(value)
                })
                .map(Break);
        }
        let outcome = HistoryAccess(self).admit_with(
            settings,
            hook,
            HistoryRequest::Prepare(None),
            prior.as_ref().map(|(epoch, _)| epoch.as_str()),
            end,
            |h| {
                let epoch = h.epoch().to_owned();
                let ctx = h.call()?;
                let (step, policy) = entry.admit(ctx, hook, expected)?;
                let news_by = entry.expiry - Duration::from_secs(2);
                let decision = ctx.history_idle_step(hook, step, news_by, |ctx| {
                    if !output.win() {
                        return Err(Refusal::Conflict);
                    }
                    entry.compare(ctx, hook)
                })?;
                let outcome = match decision {
                    Break(reply) => Break(output.answer(Target::History(epoch), reply)?),
                    Continue(delay) => {
                        let retry = u32::try_from(delay.as_millis())
                            .map_err(|_| Refusal::Failed)?
                            .max(1);
                        Continue((epoch, policy, output.delay(retry)?))
                    }
                };
                entry.compare(ctx, hook)?;
                Ok(outcome)
            },
        )?;
        Ok(outcome.map_continue(|(epoch, policy, retry)| {
            (
                IdleResume {
                    entry,
                    epoch,
                    policy,
                },
                retry,
            )
        }))
    }
}
