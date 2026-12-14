//! A private or peer Slow wait. Keep only the policy machine and comparison
//! inputs between entries, never the private owner or a prepared decision.
mod ready;
use super::*;
use crate::{
    consumers,
    socket::native::{Prior, SlowResume, Stamp},
    writer,
};
use squeal_json::{array, to_string};
use squeal_keys::{digest::sha256, volatile::VtPattern};
use squeal_policy::LoadedPolicy;
use squeal_store::StoreKind;

pub(in crate::service) struct SlowSeed {
    pub(in crate::service::hooks::drive) clock: Clock,
    pub(in crate::service::hooks::drive) deadline: Instant,
    pub(in crate::service) policy: [u8; 32],
    pub(in crate::service::hooks::drive) machine: Slow,
}

pub(in crate::service) struct SlowWait {
    seed: SlowSeed,
    stamp: Stamp,
    accepted: Option<HandoffStamp>,
    head: Option<Option<String>>,
}

pub(in crate::service) enum SlowStep {
    Delay(SlowWait, Duration),
    Tree(SlowTree, Instant),
    Done(Reply),
}

pub(in crate::service) struct SlowTree(SlowWait);
impl SlowTree {
    /// Call once after releasing ownership. A failed probe is a result too.
    pub(in crate::service) fn complete(mut self, head: Option<String>) -> Result<SlowWait> {
        if head.as_ref().is_some_and(|s| s.capacity() > 128) {
            return Err(Refusal::TooLarge);
        }
        self.0.head = Some(head);
        Ok(self.0)
    }
}

pub(in crate::service) fn digest(p: &LoadedPolicy) -> [u8; 32] {
    let value = array![p.policy.clone(), &p.problems, p.unparsed, &p.unknown_keys];
    sha256(&[to_string(&value).as_bytes()])
}

pub(super) fn check_policy(s: &hook_read::Step<'_>, expected: Option<[u8; 32]>) -> io::Result<()> {
    if expected.is_some_and(|d| d != digest(s.guard.external().policy())) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

pub(in crate::service) fn prepare_slow(hook: &Hook) -> Result<&Prepare> {
    let Action::Prepare(p) = &hook.action else {
        return Err(Refusal::Invalid);
    };
    if hook.agent != "main" || !matches!(p.event, Event::StopSlow { guarded: false }) {
        return Err(Refusal::Invalid);
    }
    Ok(p)
}

impl SlowSeed {
    /// Attach only the stamp confirmed by RecordWait, never a later read.
    pub(in crate::service) fn recorded(self, stamp: Stamp) -> SlowWait {
        SlowWait {
            seed: self,
            stamp,
            accepted: None,
            head: None,
        }
    }
}

fn compare(
    ctx: &Live<'_>,
    hook: &Hook,
    stamp: &Stamp,
    accepted: Option<HandoffStamp>,
) -> Result<()> {
    let (c, p) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    if p.identity().harness != hook.harness {
        return Err(Refusal::Conflict);
    }
    ctx.recheck()?;
    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        consumers::compare_prior(tx, &ctx.key, Some(c), hook, &Prior::Expected(stamp.clone()))?;
        if accepted.is_some() && accepted != c.handoff_stamp(tx)? {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        Ok(())
    })
    .map_err(|_| Refusal::Conflict)?;
    ctx.book.quiescent(p).map_err(refusal)?;
    Ok(())
}

fn external(ctx: &Live<'_>, p: &Prepare, end: Instant) -> Result<context::External> {
    context::External::acquire(
        ctx.scratch,
        ctx.env,
        now()?,
        p.process.as_ref(),
        ctx.presence()?,
        VtPattern::Node24_21,
        end,
    )
    .map_err(unavailable)
}

impl SlowWait {
    /// Charge the policy machine separately (189). The table owns the literal
    /// settings and Prepare. The only other heap data are the generation and Git.
    pub(in crate::service) fn retention(&self) -> (&Slow, usize) {
        let git = self
            .head
            .as_ref()
            .and_then(Option::as_ref)
            .map_or(0, String::capacity);
        let bytes = size_of::<Self>()
            .saturating_add(self.stamp.generation.0.capacity())
            .saturating_add(git);
        (&self.seed.machine, bytes)
    }

    pub(in crate::service) fn resume_inputs(self) -> Result<(Stamp, SlowResume)> {
        let progress = self.seed.machine.into_progress().ok_or(Refusal::Conflict)?;
        let since_ms = match progress.phase {
            stop::SlowPhase::Groups { since_ms, .. } => Some(since_ms),
            _ => None,
        };
        Ok((
            self.stamp,
            SlowResume {
                policy: squeal_keys::digest::hex(&self.seed.policy),
                handoff: self.accepted.map(|s| s.nonce().to_owned()),
                since_ms,
                clean_head: self.head.flatten(),
            },
        ))
    }

    /// Discard this view after the read-only poll. Only admit can rebind it.
    pub(in crate::service) fn hint_inputs(
        &self,
        step: &hook_read::Step<'_>,
    ) -> io::Result<(&Slow, Option<&str>)> {
        check_policy(step, Some(self.seed.policy))?;
        let facts = step.facts.as_ref().ok_or(io::ErrorKind::InvalidData)?;
        if !facts.fast.recorded
            || (self.accepted.is_some() && self.accepted != facts.guard.handoff())
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok((
            &self.seed.machine,
            self.head.as_ref().and_then(|h| h.as_deref()),
        ))
    }

    fn admit(mut self, ctx: &mut Live<'_>, hook: &Hook, bind: bool) -> Result<Self> {
        ctx.deadline = ctx.deadline.min(self.seed.deadline);
        let p = prepare_slow(hook)?;
        compare(ctx, hook, &self.stamp, self.accepted)?;
        if digest(external(ctx, p, ctx.deadline)?.policy()) != self.seed.policy {
            return Err(Refusal::Conflict);
        }
        self.seed.machine = self
            .seed
            .machine
            .rebind_unbound(pin(ctx)?.turn(), bind)
            .ok_or(Refusal::Conflict)?;
        ctx.recheck()?;
        Ok(self)
    }
}

impl Live<'_> {
    pub(in crate::service) fn slow_seed(&self, hook: &Hook, clock: Clock) -> Result<SlowSeed> {
        let p = prepare_slow(hook)?;
        let deadline = clock.slow_deadline();
        let ext = external(self, p, self.deadline.min(deadline))?;
        let sides = crate::hook_registration::sides(ext.policy())?;
        let policy =
            stop_facts::Policy::read(self.env, &ext, &sides).map_err(|_| Refusal::Failed)?;
        let machine = policy
            .begin_slow(hook.harness, clock.started(), pin(self)?.turn())
            .map_err(|_| Refusal::Failed)?
            .ok_or(Refusal::Unavailable)?;
        crate::hook_view::check_policy(self.env.root(), ext.policy()).map_err(unavailable)?;
        self.recheck()?;
        Ok(SlowSeed {
            clock,
            deadline,
            policy: digest(ext.policy()),
            machine,
        })
    }

    /// Win the unbound checkout before committing to this engine, including a
    /// first live Pending. Only the bound book can continue from that point.
    pub(in crate::service) fn resume_slow(
        &mut self,
        hook: &Hook,
        state: SlowWait,
        win: impl FnOnce() -> bool,
    ) -> Result<Reply> {
        self.engine()?;
        let state = state.admit(self, hook, true)?;
        if !win() {
            return Err(Refusal::Conflict);
        }
        let step = Step::resume_slow(self, hook, state.seed, state.head, state.accepted)?;
        run(self, step)
    }

    /// Exactly one historical observation. No Pending and no deferred decision.
    pub(in crate::service) fn history_slow(
        &mut self,
        hook: &Hook,
        state: SlowWait,
        win: impl FnOnce() -> bool,
        active: impl Fn() -> bool + Send + 'static,
    ) -> Result<SlowStep> {
        self.history_presence()?;
        let mut state = state.admit(self, hook, false)?;
        let prepare = prepare_slow(hook)?;
        let clock = state.seed.clock;
        let mode = Mode::RecordedStop(self.env);
        let next = observe(self, hook.harness, prepare, mode, Plan::Facts, |s| {
            check_policy(&s, Some(state.seed.policy))?;
            decide(
                s,
                &mut state.seed.machine,
                &mut state.accepted,
                clock,
                state.head.as_ref().and_then(|h| h.as_deref()),
                mode,
            )
        })?;
        compare(self, hook, &state.stamp, state.accepted)?;
        let finish = |guard: &hook_read::Guard| {
            if !win() {
                return Err(Refusal::Conflict);
            }
            #[cfg(test)]
            probe::effect();
            crate::hook_view::check_policy(self.env.root(), guard.external().policy())
                .map_err(unavailable)
        };
        match next {
            Next::Pending(ms) => {
                if !state
                    .seed
                    .machine
                    .fits(stop::MAX_ASKED_NAMES, stop::MAX_ASKED_BYTES)
                {
                    return Err(Refusal::TooLarge);
                }
                Ok(SlowStep::Delay(state, Duration::from_millis(ms.into())))
            }
            Next::Tree(by) if state.head.is_none() => {
                Ok(SlowStep::Tree(SlowTree(state), clock.by(by)))
            }
            Next::Silent(guard) => {
                finish(&guard)?;
                self.recheck()?;
                Ok(SlowStep::Done(answer(self, Answer::Silent)))
            }
            Next::Take(hold) => {
                finish(&hold.guard)?;
                report::take(self, mode, hook.harness, prepare, *hold, active).map(SlowStep::Done)
            }
            Next::Request { .. } | Next::Tree(_) | Next::RecheckAbsence => Err(Refusal::Failed),
        }
    }
}
