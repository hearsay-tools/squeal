//! Registered native Fast only. A pause is local, pre-admission work, not
//! Pending. Never put it on a wire, resume on an engine or transport a pin.
use super::*;
use crate::{
    hook_presence::{Decision, Git},
    scratch::Scratch,
    service::hooks::EventFence,
    socket::{Settings, native::Prior},
};
use std::ops::ControlFlow::{self, Break, Continue};

type Outcome = Result<ControlFlow<Reply, Pause>>;

// A private pair owns its inputs itself. A service checkout already has
// them, so only Progress needs to survive there alongside the prior/epoch.
pub(in crate::service) struct Resume {
    progress: Progress,
    hook: Hook,
    expected: Prior,
    scratch: Scratch,
    settings: Settings,
    peer: Option<String>,
}

pub(in crate::service) struct Progress {
    clock: Clock,
    end: Instant,
    policy: [u8; 32],
    state: FastState,
    head: Option<Option<String>>,
}

pub(in crate::service) enum Request {
    Delay(u32),
    ReadTree(Instant),
}

impl Progress {
    pub(in crate::service) fn expiry(&self) -> Instant {
        self.end
    }

    pub(in crate::service) fn head_bytes(&self) -> usize {
        self.head
            .as_ref()
            .and_then(Option::as_ref)
            .map_or(0, String::capacity)
    }

    pub(in crate::service) fn probe(&mut self, git: Git<'_>, by: Instant) -> Result<()> {
        if self.head.is_some() {
            return Err(Refusal::Conflict);
        }
        self.head = Some(git.probe_head(by).map_err(unavailable)?);
        Ok(())
    }
}

pub(in crate::service) struct Pause {
    request: Request,
    resume: Box<Resume>,
}

impl Pause {
    pub(in crate::service) fn delay_ms(&self) -> Option<u32> {
        match self.request {
            Request::Delay(ms) => Some(ms),
            Request::ReadTree(_) => None,
        }
    }

    /// Only after closing the owner, and sleeping delay_ms if applicable.
    pub(in crate::service) fn outside(self) -> Result<Box<Resume>> {
        let mut resume = self.resume;
        if let Request::ReadTree(by) = self.request {
            let git = Git {
                scratch: &resume.scratch,
                settings: &resume.settings,
            };
            resume.progress.probe(git, by)?;
        }
        Ok(resume)
    }
}

fn peer<'a>(ctx: &'a Live<'_>) -> Result<Option<&'a str>> {
    match &ctx.fence {
        EventFence::Service(f) => Ok(Some(f.history.ok_or(Refusal::Conflict)?.epoch())),
        EventFence::Private(_) => Ok(None),
    }
}

impl Resume {
    pub(in crate::service) fn reenter(self: Box<Self>, ctx: &mut Live<'_>, hook: &Hook) -> Outcome {
        if *hook != self.hook
            || *ctx.settings != self.settings
            || peer(ctx)? != self.peer.as_deref()
        {
            return Err(Refusal::Conflict);
        }
        // The literal root and clone id can outlive a reinitialized scratch.
        self.scratch
            .validate_root(&ctx.settings.root)
            .map_err(unavailable)?;
        ctx.fast_local(hook, &self.expected, Some(self.progress))
    }
}

impl Live<'_> {
    pub(in crate::service) fn historical_fast(&mut self, hook: &Hook, prior: &Prior) -> Outcome {
        self.fast_local(hook, prior, None)
    }

    fn fast_local(&mut self, hook: &Hook, prior: &Prior, progress: Option<Progress>) -> Outcome {
        let next = run(self, hook, prior, progress, || true)?;
        let epoch = peer(self)?;
        Ok(next.map_continue(|(request, progress)| Pause {
            request,
            resume: Box::new(Resume {
                progress,
                hook: hook.clone(),
                expected: prior.clone(),
                scratch: self.scratch.clone(),
                settings: self.settings.clone(),
                peer: epoch.map(str::to_owned),
            }),
        }))
    }
}

/// After Leave (real children) and verified launch suppression (ordinary
/// Stops). Recompare the actual prior, including the original Leave nonce.
pub(in crate::service) fn run(
    ctx: &mut Live<'_>,
    hook: &Hook,
    prior: &Prior,
    progress: Option<Progress>,
    mut win: impl FnMut() -> bool,
) -> Result<ControlFlow<Reply, (Request, Progress)>> {
    let (Action::Prepare(p), Prior::Expected(stamp)) = (&hook.action, prior) else {
        return Err(Refusal::Invalid);
    };
    // Pi's settle is its Stop (032-384, tag 18 only).
    if !matches!(
        p.event,
        Event::Stop { guarded: false, .. } | Event::SubagentStop { .. }
    ) && !(hook.harness == Harness::Pi && p.event == Event::Settle)
    {
        return Err(Refusal::Invalid);
    }
    let mut step = match &progress {
        Some(r) => Step::resume_unbound(ctx, hook, r.clock, r.end)?,
        None => Step::take(ctx, hook)?,
    };
    let decision = ctx.history_presence()?.decision();
    #[cfg(test)]
    if let Some(probe) = crate::lifecycle::PIN_ENTER.take() {
        probe();
    }
    // Beside another requester, wait. A refusal would lose this Stop's report.
    let leave = ctx.owner.live_requester(ctx.deadline, || {
        ctx.recheck()?;
        let c = consumer(ctx)?;
        let leave = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
            Ok(consumers::compare_prior(tx, &ctx.key, Some(c), hook, prior))
        })
        .map_err(unavailable)?
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => Refusal::Conflict,
            _ => Refusal::Failed,
        })?;
        ctx.book.quiescent(pin(ctx)?).map_err(refusal)?;
        ctx.recheck()?;
        Ok(leave)
    })?;
    if matches!(p.event, Event::SubagentStop { fork: true, .. }) {
        // enter unregisters a fork immediately, without a reservation.
        if progress.is_some() || !win() {
            return Err(Refusal::Conflict);
        }
        enter(ctx, &step, stamp.turn, 0., leave)?;
        return Ok(Break(Reply::Answer {
            generation: Some(stamp.generation.clone()),
            report: None,
            answer: Answer::Silent,
        }));
    }
    let ext = context::External::acquire(
        ctx.scratch,
        ctx.env,
        now()?,
        p.process.as_ref(),
        ctx.presence()?,
        squeal_keys::volatile::VtPattern::Node24_21,
        ctx.deadline,
    )
    .map_err(unavailable)?;
    let policy = ext.policy();
    let state = match progress {
        Some(r) => {
            if r.state.leaving_at != leave || r.policy != digest(policy) {
                return Err(Refusal::Conflict);
            }
            if let Some(head) = r.head {
                step.cache_head(head)?;
            }
            r.state
        }
        None => {
            enter(ctx, &step, stamp.turn, wait_ms(ctx, &ext)?, leave)?.ok_or(Refusal::Invalid)?
        }
    };
    if state.machine.ensure_if_stale() && !matches!(decision, Decision::Stopped { .. }) {
        return Err(Refusal::Unavailable);
    }
    let mut driver = Driver::new(step, state, stamp.turn);
    let mut reads = 0;
    let request = loop {
        // Precheck has no lease. Every other phase starts by reserving.
        if driver.phase != Phase::Precheck && !win() {
            return Err(Refusal::Conflict);
        }
        reads += 1;
        let by = reread::until(ctx, reads);
        let next = match driver.observe(ctx, observe::Source::Recorded(policy), by) {
            Ok(next) => next,
            Err(miss) => {
                // Another session wrote to the store. The same phase again.
                reread::again_until(ctx, miss, reads)?;
                continue;
            }
        };
        reads = 0;
        match next {
            Next::Again(phase) => driver.phase = phase,
            Next::Done(reply) => return Ok(Break(reply)),
            Next::Pending(ms) => break Request::Delay(ms),
            Next::Tree(by) => {
                break Request::ReadTree(driver.step.entry().clock.by(by).min(ctx.deadline));
            }
        }
    };
    ctx.recheck()?;
    Ok(Continue((
        request,
        Progress {
            clock: driver.step.entry().clock,
            end: ctx.deadline,
            policy: digest(policy),
            state: driver.state,
            head: driver.step.clean_head().map(|h| h.map(str::to_owned)),
        },
    )))
}
