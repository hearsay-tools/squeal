//! Trusted, unbound waiting Stop. No token, owner, result or reservation survives a step.
//! Caller holds the exact original hook/settings; only 193 may supply frozen progress.
mod progress;
use super::*;
use crate::{
    consumers::{self, TurnStamp},
    observer_time::Local,
    service::hooks::EventFence,
    settlement::observer::{Binding, Hold, Issued},
    socket::native::{Prior, Stamp},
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

pub(in crate::service) struct SlowObserver {
    seed: SlowSeed,
    stamp: Stamp,
    accepted: Option<HandoffStamp>,
    head: Option<Option<String>>,
}

pub(in crate::service) enum SlowStep {
    Delay(SlowObserver, Duration),
    Tree(SlowTree, Instant),
    Done(Reply),
}

pub(in crate::service) struct SlowTree(SlowObserver);
impl SlowTree {
    /// Call once after releasing ownership. A failed probe is a result too.
    pub(in crate::service) fn complete(mut self, head: Option<String>) -> Result<SlowObserver> {
        if head.as_ref().is_some_and(|s| s.capacity() > 128) {
            return Err(Refusal::TooLarge);
        }
        self.0.head = Some(head);
        Ok(self.0)
    }
}

pub(in crate::service) fn digest(p: &LoadedPolicy) -> [u8; 32] {
    // HEAD is separate: the one cached Git observation must survive arrival.
    let value = array![p.policy.clone(), &p.problems, p.unparsed, &p.unknown_keys];
    sha256(&[to_string(&value).as_bytes()])
}

pub(super) fn check_policy(s: &hook_read::Step<'_>, expected: Option<[u8; 32]>) -> io::Result<()> {
    if expected.is_some_and(|d| d != digest(s.guard.external().policy())) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

fn prepare(hook: &Hook) -> Result<&Prepare> {
    let Action::Prepare(p) = &hook.action else {
        return Err(Refusal::Invalid);
    };
    if hook.agent != "main" || !matches!(p.event, Event::StopSlow { guarded: false }) {
        return Err(Refusal::Invalid);
    }
    Ok(p)
}

impl SlowSeed {
    /// Attach only the stamp confirmed by RecordWait/issue, never a later read.
    pub(in crate::service) fn recorded(self, stamp: Stamp) -> SlowObserver {
        SlowObserver {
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
) -> Result<TurnStamp> {
    let (c, p) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
    if p.identity().harness != hook.harness {
        return Err(Refusal::Conflict);
    }
    ctx.recheck()?;
    let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        consumers::compare_prior(tx, &ctx.key, Some(c), hook, &Prior::Expected(stamp.clone()))?;
        if accepted.is_some() && accepted != c.handoff_stamp(tx)? {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        c.turn_stamp(tx)
    })
    .map_err(|_| Refusal::Conflict)?;
    ctx.book.quiescent(p).map_err(refusal)?;
    Ok(turn)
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

impl SlowObserver {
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
        let p = prepare(hook)?;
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

// Only ask for secrets at terminal commit. The caller resamples 192's binding
// and gives up the original issued pair here, not on delay or Git.
type Burn<'a> = Option<&'a mut dyn FnMut() -> Result<(Binding, Issued)>>;

impl Live<'_> {
    /// Before issue, read eligibility without inspecting holds, results or sides.
    pub(in crate::service) fn slow_seed(&self, hook: &Hook, local: &Local) -> Result<SlowSeed> {
        Ok(self.slow_inputs(hook, local)?.0)
    }

    fn slow_inputs(&self, hook: &Hook, local: &Local) -> Result<(SlowSeed, context::External)> {
        self.history_presence()?;
        let p = prepare(hook)?;
        let started = u64::try_from(p.started_ms).map_err(|_| Refusal::Invalid)?;
        if started.min(local.evidence.epoch_ms) != local.evidence.started_ms {
            return Err(Refusal::Conflict);
        }
        let clock = Clock::observer(local);
        let ext = external(self, p, self.deadline.min(local.deadline))?;
        let sides = crate::hook_registration::sides(ext.policy())?;
        let policy =
            stop_facts::Policy::read(self.env, &ext, &sides).map_err(|_| Refusal::Failed)?;
        let machine = policy
            .begin_slow(hook.harness, clock.started(), pin(self)?.turn())
            .map_err(|_| Refusal::Failed)?
            .ok_or(Refusal::Unavailable)?;
        crate::hook_view::check_policy(self.env.root(), ext.policy()).map_err(unavailable)?;
        self.recheck()?;
        let seed = SlowSeed {
            clock,
            deadline: local.deadline,
            policy: digest(ext.policy()),
            machine,
        };
        Ok((seed, ext))
    }

    /// Win the unbound checkout before committing to this engine, including a
    /// first live Pending. Only the bound book can continue from that point.
    pub(in crate::service) fn resume_slow(
        &mut self,
        hook: &Hook,
        state: SlowObserver,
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
        state: SlowObserver,
        win: impl FnOnce() -> bool,
        burn: Burn<'_>,
    ) -> Result<SlowStep> {
        self.history_slow_checked(hook, state, win, burn, || true)
    }

    /// Private pairs can disappear after winning, even during writer admission.
    /// `active` runs in the writer, so it must not block or consume input.
    pub(in crate::service) fn history_slow_checked(
        &mut self,
        hook: &Hook,
        state: SlowObserver,
        win: impl FnOnce() -> bool,
        burn: Burn<'_>,
        active: impl Fn() -> bool + Send + 'static,
    ) -> Result<SlowStep> {
        self.history_presence()?;
        if matches!(self.fence, EventFence::Private(_)) != burn.is_some() {
            return Err(Refusal::Invalid);
        }
        let mut state = state.admit(self, hook, false)?;
        let prepare = prepare(hook)?;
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
        let turn = compare(self, hook, &state.stamp, state.accepted)?;
        let commit = |ctx: &mut Live<'_>, hold: Option<Hold>, guard: hook_read::Guard| {
            if !win() {
                return Err(Refusal::Conflict);
            }
            #[cfg(test)]
            probe::effect();
            crate::hook_view::check_policy(ctx.env.root(), guard.external().policy())
                .map_err(unavailable)?;
            match burn {
                Some(issue) => {
                    let (binding, issued) = issue()?;
                    let history = ctx.main_guard()?;
                    let next = ctx
                        .book
                        .finish_observer(
                            pin(ctx)?,
                            &turn,
                            binding,
                            (issued, hold),
                            ctx.deadline,
                            move |tx| {
                                Ok(history.revalidate(tx)? && guard.revalidate(tx)? && active())
                            },
                        )
                        .map_err(failure)?;
                    ctx.advance(next)
                }
                None => match hold {
                    Some(hold) => report::commit(ctx, hold, guard),
                    None => ctx.recheck(),
                },
            }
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
                commit(self, None, *guard)?;
                Ok(SlowStep::Done(answer(self, Answer::Silent)))
            }
            Next::Take(hold) => report::take(
                self,
                mode,
                hook.harness,
                prepare,
                *hold,
                |ctx, hold, guard| commit(ctx, Some(hold), guard),
            )
            .map(SlowStep::Done),
            Next::Request { .. } | Next::Tree(_) | Next::RecheckAbsence => Err(Refusal::Failed),
        }
    }
}
