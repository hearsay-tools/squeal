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

// Step's owned entry and the H machine only. park_first/resume_first carry
// no checkout. Keep the durable turn for H, not an old book's local counter.
pub(in crate::service) struct Resume {
    parked: Parked,
    hook: Hook,
    expected: Prior,
    scratch: Scratch,
    settings: Settings,
    peer: Option<String>,
    policy: squeal_policy::LoadedPolicy,
    head: Option<Option<String>>,
    end: Instant,
}

enum Request {
    Delay(u32),
    ReadTree(Instant),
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
    /// A failed probe is a cached non-exemption. No HEAD input from a client.
    pub(in crate::service) fn outside(self) -> Result<Box<Resume>> {
        let mut resume = self.resume;
        if let Request::ReadTree(by) = self.request {
            let git = Git {
                scratch: &resume.scratch,
                settings: &resume.settings,
            };
            resume.head = Some(match git.clean_head(by) {
                Ok(head) => head,
                // The Git sub-budget can expire before Fast. Never retry a
                // timed-out probe or treat a failed cleanup as a dirty tree.
                Err(e) if e.kind() == io::ErrorKind::TimedOut => None,
                Err(e) => return Err(unavailable(e)),
            });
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
        // Validate the original inode-bound marker, not just the new call's.
        self.scratch
            .validate_root(&ctx.settings.root)
            .map_err(unavailable)?;
        ctx.deadline = ctx.deadline.min(self.end);
        let mut step = Step::resume_first(ctx, self.parked)?;
        if let Some(head) = self.head {
            step.cache_head(head)?;
        }
        run(ctx, hook, &self.expected, step, Some(self.policy))
    }
}

impl Live<'_> {
    /// After Leave (real children) and verified launch suppression (ordinary
    /// Stops). Recompare the actual prior, including the original Leave nonce.
    pub(in crate::service) fn historical_fast(&mut self, hook: &Hook, prior: &Prior) -> Outcome {
        let Action::Prepare(p) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        if !matches!(
            p.event,
            Event::Stop { guarded: false, .. } | Event::SubagentStop { .. }
        ) {
            return Err(Refusal::Invalid);
        }
        let step = Step::take(self, hook)?;
        run(self, hook, prior, step, None)
    }
}

fn run(
    ctx: &mut Live<'_>,
    hook: &Hook,
    prior: &Prior,
    mut step: Step<'_>,
    policy: Option<squeal_policy::LoadedPolicy>,
) -> Outcome {
    let Prior::Expected(stamp) = prior else {
        return Err(Refusal::Invalid);
    };
    let decision = ctx.history_presence()?.decision();
    let leave = ctx.owner.exclusive(ctx.deadline, || {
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
        ctx.recheck()?;
        Ok(leave)
    })?;
    let (state, policy) = match (step.take_fast()?, policy) {
        (Some(state), Some(policy)) if state.leaving_at == leave => (state, policy),
        (None, None) => {
            let ext = if matches!(step.prepare().event, Event::SubagentStop { fork: true, .. }) {
                None
            } else {
                Some(
                    context::External::acquire(
                        ctx.scratch,
                        ctx.env,
                        now()?,
                        step.prepare().process.as_ref(),
                        ctx.presence()?,
                        squeal_keys::volatile::VtPattern::Node24_21,
                        ctx.deadline,
                    )
                    .map_err(unavailable)?,
                )
            };
            let wait = ext.as_ref().map_or(Ok(0.), |ext| wait_ms(ctx, ext))?;
            let Some(state) = enter(ctx, &step, stamp.turn, wait, leave)? else {
                return Ok(Break(Reply::Answer {
                    generation: Some(stamp.generation.clone()),
                    report: None,
                    answer: Answer::Silent,
                }));
            };
            (state, ext.ok_or(Refusal::Invalid)?.policy().clone())
        }
        _ => return Err(Refusal::Conflict),
    };
    if state.machine.ensure_if_stale() && !matches!(decision, Decision::Stopped { .. }) {
        return Err(Refusal::Unavailable);
    }
    let mut driver = Driver::new(step, state, stamp.turn);
    let request = loop {
        match driver.observe(ctx, observe::Source::Recorded(&policy))? {
            Next::Again(phase) => driver.phase = phase,
            Next::Done(reply) => return Ok(Break(reply)),
            Next::Pending(ms) => break Request::Delay(ms),
            Next::Tree(by) => {
                break Request::ReadTree(driver.step.clock().by(by).min(ctx.deadline));
            }
        }
    };
    ctx.recheck()?;
    Ok(Continue(Pause {
        request,
        resume: Box::new(Resume {
            hook: hook.clone(),
            expected: prior.clone(),
            scratch: ctx.scratch.clone(),
            settings: ctx.settings.clone(),
            peer: peer(ctx)?.map(str::to_owned),
            policy,
            head: None,
            end: ctx.deadline,
            parked: driver.step.park_first(driver.state),
        }),
    }))
}
