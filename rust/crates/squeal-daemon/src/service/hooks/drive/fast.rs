//! Fast Stop and shim settlement. Polls retain policy state, never a lease.
mod absent;
mod child;
mod decide;
#[allow(dead_code)] // 032-205: remove when native admission joins the historical driver.
mod history;
mod observe;
mod output;
use super::*;
use crate::{
    consumers::{self, LeaveStamp, Slot},
    context, delivery,
    hook_read::{self, Mode, Plan},
    hook_registration, hook_view,
    settlement::Action as Write,
    stop_facts, stop_text, writer,
};
pub(in crate::service::hooks) use absent::Absent;
pub(super) use absent::control;
use squeal_hooks::{Answer, PiRegistration, stop::FastAction};
use squeal_json::JsString;
use squeal_store::StoreKind;
use std::io;

fn unavailable(e: io::Error) -> Refusal {
    match e.kind() {
        io::ErrorKind::FileTooLarge => Refusal::TooLarge,
        io::ErrorKind::WouldBlock => Refusal::Busy,
        _ => Refusal::Unavailable,
    }
}

fn consumer<'a>(ctx: &'a Live<'_>) -> Result<&'a consumers::Pin> {
    Ok(&ctx.pins.as_ref().ok_or(Refusal::Conflict)?.0)
}

impl Applied {
    fn done(self) -> Result<()> {
        match self {
            Self::Done => Ok(()),
            Self::Moved => Err(Refusal::Conflict),
        }
    }
}

fn register(ctx: &mut Live<'_>, step: &Step<'_>) -> Result<Option<JsString>> {
    let inputs = hook_registration::Inputs {
        scratch: ctx.scratch,
        env: ctx.env,
        presence: ctx.presence()?,
    };
    let (opened, seed) = hook_registration::at_stop(
        ctx.owner,
        &mut ctx.fence,
        &ctx.key,
        step.harness(),
        step.prepare().process.as_ref(),
        now()?,
        inputs,
        ctx.deadline,
    )?
    .ok_or(Refusal::Conflict)?;
    ctx.adopt(opened.consumer)?;
    let c = consumer(ctx)?;
    let p = hook_read::Presentation::new(ctx.env).map_err(unavailable)?;
    let display = p.display(&step.prepare().command);
    let text = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| {
        if !c.current(tx)? {
            return Err(rusqlite::Error::InvalidQuery);
        }
        delivery::at_stop(tx, c, &seed, &display)
    })
    .map_err(unavailable)?;
    if text
        .as_ref()
        .is_some_and(|s| s.len_utf16() > squeal_hooks::header::MESSAGE_CAP)
    {
        return Err(Refusal::TooLarge);
    }
    Ok(text)
}

fn begin(
    ctx: &mut Live<'_>,
    step: &Step<'_>,
    owner: &hook_view::Owner<'_>,
    leaving_at: Option<LeaveStamp>,
) -> Result<Option<FastState>> {
    let event = &step.prepare().event;
    let registered = ctx.pins.is_some();
    let fork = matches!(event, Event::SubagentStop { fork: true, .. });
    let wait = if fork || !registered && matches!(event, Event::SubagentStop { .. }) {
        0.
    } else {
        let ext = owner
            .external(
                now()?,
                step.prepare().process.as_ref(),
                ctx.presence()?,
                ctx.deadline,
            )
            .map_err(unavailable)?;
        wait_ms(ctx, &ext)?
    };
    let turn = ctx.pins.as_ref().map_or(0, |(_, p)| p.turn());
    enter(ctx, step, turn, wait, leaving_at)
}

fn wait_ms(ctx: &Live<'_>, ext: &context::External) -> Result<f64> {
    let sides = hook_registration::sides(ext.policy())?;
    Ok(stop_facts::Policy::read(ctx.env, ext, &sides)
        .map_err(|_| Refusal::Failed)?
        .wait_ms)
}

fn enter(
    ctx: &mut Live<'_>,
    step: &Step<'_>,
    turn: u64,
    wait: f64,
    leaving_at: Option<LeaveStamp>,
) -> Result<Option<FastState>> {
    match stop::enter(
        step.harness(),
        &step.prepare().event,
        ctx.pins.is_some(),
        turn,
        step.clock().started(),
        wait,
    ) {
        stop::Entry::Skip => Ok(None),
        stop::Entry::Unregister => {
            ctx.end_child()?;
            Ok(None)
        }
        stop::Entry::End { .. } => Err(Refusal::Invalid),
        stop::Entry::Fast(machine) => Ok(Some(FastState {
            machine,
            leaving_at,
            registration: None,
        })),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Precheck,
    News,
    Decide,
}
enum Next {
    Pending(u32),
    Tree(u64),
    Again(Phase),
    Done(Reply),
}

struct Driver<'a> {
    state: FastState,
    phase: Phase,
    // The local policy continuation keeps the original epoch even if our
    // own standalone silent contact retakes idle. Live checks the new pin.
    turn: u64,
    step: Step<'a>,
    pi: Option<PiRegistration>,
    debt: Option<settlement::Bundle>,
    #[cfg(test)]
    probe: Probe,
}

pub(super) fn run(ctx: &mut Live<'_>, mut step: Step<'_>) -> Result<Reply> {
    // A history call must enter through historical_fast with the original
    // comparison. In particular it must never commit a second Leave here.
    if ctx.history.is_some() {
        return Err(Refusal::Invalid);
    }
    if ctx.pins.is_some()
        && step.state_mut().is_none()
        && matches!(
            step.prepare().event,
            Event::SubagentStop { fork: false, .. }
        )
    {
        let stamp = child::mark(ctx)?;
        return ctx.fast_after_leave(step, stamp);
    }
    drive_step(
        ctx,
        step,
        None,
        None,
        #[cfg(test)]
        Probe::default(),
    )
}

#[cfg(test)]
#[derive(Default)]
struct Probe {
    history: Option<bool>,
    before_end: Option<fn(&Live<'_>, u64)>,
}

#[cfg(all(test, feature = "daemon-allocator"))]
impl<'a> Step<'a> {
    pub(in crate::service) fn fast_fixture(
        self,
        ctx: &mut Live<'a>,
        history: Option<bool>,
        before_end: Option<fn(&Live<'_>, u64)>,
    ) -> Result<Reply> {
        drive_step(
            ctx,
            self,
            None,
            None,
            Probe {
                history,
                before_end,
            },
        )
    }
}

fn drive_step(
    ctx: &mut Live<'_>,
    mut step: Step<'_>,
    prior: Option<&squeal_hooks::WaitId>,
    leave: Option<LeaveStamp>,
    #[cfg(test)] probe: Probe,
) -> Result<Reply> {
    let owner = hook_view::Owner::bind(
        ctx.scratch,
        ctx.engine()?,
        ctx.settings,
        ctx.engine()?.incarnation(),
    )
    .map_err(unavailable)?;
    let generation = ctx.pins.as_ref().map(|(c, _)| c.generation().clone());
    let mut state = match step.take_fast()? {
        Some(state) => state,
        None => match begin(ctx, &step, &owner, leave)? {
            Some(state) => state,
            None => {
                return Ok(Reply::Answer {
                    generation,
                    report: None,
                    answer: Answer::Silent,
                });
            }
        },
    };
    if state.machine.mark_leaving() {
        let stamp = state.leaving_at.ok_or(Refusal::Conflict)?;
        let c = consumer(ctx)?;
        if !writer::snapshot(ctx.scratch, StoreKind::Main, |tx| stamp.current(tx, c))
            .map_err(unavailable)?
        {
            return Err(Refusal::Conflict);
        }
    }
    if ctx.pins.is_none() {
        if let Some(wait) = observe::grace(ctx, &owner, &step, &mut state.machine)? {
            return absent::park(ctx, step, state, prior, wait.retry_ms);
        }
        absent::win(ctx, step.harness(), prior)?;
        state.registration = register(ctx, &step)?;
    }
    let mut driver = Driver::new(step, state, pin(ctx)?.turn());
    #[cfg(test)]
    {
        driver.probe = probe;
    }
    loop {
        match driver.observe(ctx, observe::Source::Live(&owner))? {
            Next::Pending(retry) => {
                return driver.step.pending(ctx, State::Fast(driver.state), retry);
            }
            Next::Tree(by) => {
                let end = driver.step.clock().by(by).min(ctx.deadline);
                driver
                    .step
                    .cache_head(stop_facts::clean_head(ctx.scratch, ctx.env, end))?;
                ctx.recheck()?;
            }
            Next::Again(phase) => driver.phase = phase,
            Next::Done(reply) => return Ok(reply),
        }
    }
}

impl<'a> Driver<'a> {
    fn new(step: Step<'a>, state: FastState, turn: u64) -> Self {
        let phase = if state.machine.ensure_if_stale() {
            Phase::Precheck
        } else {
            Phase::Decide
        };
        Self {
            state,
            phase,
            turn,
            step,
            pi: None,
            debt: None,
            #[cfg(test)]
            probe: Probe::default(),
        }
    }
}
