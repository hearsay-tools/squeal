//! A missing main has no receipt. Admit the entire answer and apply its
//! immediate effect on the uncommitted consumer, or roll back the opening.
pub(in crate::service::hooks::drive) mod recorded;
use super::*;
use crate::{
    consumers::Opened,
    hook_read::{FirstDecision, FirstPlan, FirstRequest, FirstSeed, FirstStop},
    lifecycle::{Fence, Lines, Owner},
    scratch::Scratch,
    surfaces::StopEvidence,
};
use rusqlite::{Error, Result as Sql, Transaction};
use std::{cell::Cell, rc::Rc};

pub(super) fn register(
    ctx: &mut Live<'_>,
    owner: &hook_read::Owner<'_>,
    step: Step<'_>,
    state: FastState,
) -> Result<Reply> {
    let (mut reads, mut head) = (0, None);
    loop {
        reads += 1;
        let by = reread::until(ctx, reads);
        match read(ctx, owner, &step, &state, &mut head, by) {
            Ok(reply) => return Ok(reply),
            Err(miss) => {
                if miss.moved {
                    ctx.fence.unopened()?;
                }
                reread::again_until(ctx, miss, reads)?;
            }
        }
    }
}

/// One read, from a new comparison with the disk to the opening, which starts by
/// `by` and may use the room after it: a job that its end stops is a failed one.
/// `head` keeps the one Git probe, as a registered Stop's step does.
fn read(
    ctx: &mut Live<'_>,
    owner: &hook_read::Owner<'_>,
    step: &Step<'_>,
    state: &FastState,
    head: &mut Option<Option<String>>,
    by: Instant,
) -> std::result::Result<Reply, Miss> {
    let at = now()?;
    let request = FirstRequest {
        key: &ctx.key,
        harness: step.entry().harness,
        process: step.prepare().process.as_ref(),
        command: &step.prepare().command,
        at,
        end: ctx.deadline,
    };
    let plan = request
        .fresh(owner, || {
            ctx.presence()
                .map_err(|_| io::ErrorKind::NotConnected.into())
        })
        .map_err(miss)?;
    let clock = step.entry().clock;
    if head.is_none() {
        *head = probe_by(clock, &request, &plan)?
            .map(|by| stop_facts::clean_head(ctx.scratch, ctx.env, by));
    }
    if Instant::now() >= by {
        return Err(Refusal::Unavailable.into());
    }
    ctx.recheck()?;
    let engine = ctx.engine_source()?;
    let opening = Opening {
        request,
        plan,
        clock,
        head: head.clone(),
    };
    // Revoke advances the absence epoch. Sample the pinned engine directly
    // during the transition, not ctx.presence() on the pre-revoke absence.
    let (opened, (reply, nudge)) = opening.open(
        ctx.owner,
        &mut ctx.fence,
        ctx.scratch,
        ctx.env.root(),
        state,
        || engine.presence(now()?),
    )?;
    ctx.adopt(opened.consumer)?;
    if nudge {
        decide::nudge(ctx)?;
    }
    Ok(reply)
}

// A parked registration can restore a different HEAD. Only H's ReadTree
// on the actual pin below can use this probe, including a failed probe.
fn probe_by(
    clock: Clock,
    request: &FirstRequest<'_>,
    plan: &FirstPlan<'_>,
) -> Result<Option<Instant>> {
    let by = clock
        .by(clock.started().saturating_add(1250))
        .min(request.end);
    Ok((Instant::now() < by
        && plan.policy().has_required().map_err(|_| Refusal::Failed)?
        && !request
            .harness
            .traits()
            .waiting_stop
            .is_some_and(|w| !w.recorded))
    .then_some(by))
}

/// The recorded join supplies its own FirstPlan and outside-Git result.
/// Borrow the fence separately: the plan can borrow the call's History.
pub(super) struct Opening<'a> {
    pub request: FirstRequest<'a>,
    pub plan: FirstPlan<'a>,
    pub clock: Clock,
    pub head: Option<Option<String>>,
}

impl Opening<'_> {
    /// Call only after winning absence. Adopt on success. Only Fresh calls
    /// sample again or can request a nudge after adoption. A miss that moved
    /// ended before the opening was submitted, or its job wrote nothing.
    pub(super) fn open(
        self,
        owner: &Owner,
        fence: &mut impl Fence,
        scratch: &Scratch,
        root: &std::path::Path,
        state: &FastState,
        sample: impl FnOnce() -> Result<context::Presence>,
    ) -> std::result::Result<(Opened, (Reply, bool)), Miss> {
        let Self {
            request,
            plan,
            clock,
            head,
        } = self;
        let command = request.command.as_str().ok_or(Refusal::Invalid)?;
        let policy = hook_registration::sides(plan.external().policy())?;
        let harness = request.harness;
        let mut moved = Rc::<Cell<bool>>::default();
        let opened = owner.first_stop(
            root,
            request.key,
            state.absence.as_ref().ok_or(Refusal::Conflict)?,
            request.at,
            command,
            policy,
            fence,
            request.end,
            |sides| {
                // The job that writes the registration also sets it (032-894).
                moved = sides.moved.clone();
                // An analysis recorded a result since the plan (032-878).
                let evidence = sides
                    .decision_evidence(scratch, command)
                    .inspect_err(|r| moved.set(*r == Refusal::Conflict))?;
                let seed = plan
                    .recheck(now()?, || {
                        sample().map_err(|_| io::ErrorKind::NotConnected.into())
                    })
                    .map_err(|e| {
                        let miss = miss(e);
                        moved.set(miss.moved);
                        miss.refusal
                    })?;
                let first = First {
                    machine: state.machine.clone(),
                    harness,
                    clock,
                    head,
                    evidence,
                };
                Ok((
                    seed,
                    move |tx: &Transaction<'_>,
                          seed: &FirstStop,
                          opened: &Opened,
                          data: &FirstSeed,
                          lines: &Lines| {
                        seed.decide(tx, opened, data, |mut d| {
                            d.facts.attach_sides(&first.evidence)?;
                            first.decide(tx, &opened.consumer, lines, d)
                        })
                    },
                ))
            },
        );
        opened.map_err(|refusal| Miss {
            refusal,
            moved: moved.get(),
        })
    }
}

struct First {
    machine: stop::Fast,
    harness: Harness,
    clock: Clock,
    head: Option<Option<String>>,
    evidence: StopEvidence,
}

impl First {
    fn decide(
        &self,
        tx: &Transaction<'_>,
        pin: &consumers::Pin,
        lines: &Lines,
        mut d: FirstDecision<'_>,
    ) -> Sql<(Reply, bool)> {
        let mut machine = self.machine.clone();
        d.facts.fast.registration_failures = !d.registration.known.is_empty();
        let required = d.facts.required();
        let mut view = d.facts.view(None);
        let mut action = machine.poll(self.clock.now(), &view, &required, &d.facts.fast);
        if matches!(action, FastAction::ReadTree { .. }) {
            let head = self.head.as_ref().ok_or(Error::InvalidQuery)?;
            view = d.facts.view(head.as_deref());
            action = machine.poll(self.clock.now(), &view, &required, &d.facts.fast);
        }
        if !matches!(action, FastAction::PrepareNews { register: true }) {
            return Err(Error::InvalidQuery);
        }
        let at = self.clock.now();
        let (answer, effect, nudge) = match machine.poll(at, &view, &required, &d.facts.fast) {
            FastAction::Speak(report) => {
                let answer = stop_text::admit_first(
                    self.harness,
                    &report,
                    &d.facts,
                    &d.status,
                    &d.display,
                    |room| {
                        d.registration
                            .render_first_stop(&d.display, lines, d.confirmed, room)
                    },
                )?;
                let count = report
                    .count_hold
                    .then_some(Write::CountHold { holds: view.holds });
                (answer, count, false)
            }
            FastAction::End(end) => {
                let idle = d.facts.end_turn(false, end.handoff.then_some(at));
                let effect = Write::End {
                    idle,
                    at_revision: end.at_revision,
                };
                (
                    stop_text::host_answer(self.harness, None)?,
                    Some(effect),
                    end.nudge,
                )
            }
            _ => return Err(Error::InvalidQuery),
        };
        let reply = Reply::Answer {
            generation: Some(pin.generation().clone()),
            report: None,
            answer: squeal_hooks::shell::stop_for_wire(self.harness, d.display.command, answer),
        };
        checked(&reply).map_err(|e| match e {
            Refusal::TooLarge => Lines::refused_answer(),
            _ => Error::InvalidQuery,
        })?;
        if d.facts.recorded.is_some() && (nudge || !d.facts.guard.revalidate(tx, d.external)?) {
            return Err(Error::InvalidQuery);
        }
        if let Some(effect) = effect {
            effect.at_open(tx, pin, self.harness)?;
        }
        Ok((reply, nudge))
    }
}
