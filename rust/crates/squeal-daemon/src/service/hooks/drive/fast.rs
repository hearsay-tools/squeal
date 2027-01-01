//! Fast Stop and shim settlement. Polls retain policy state, never a lease.
mod arriving;
mod child;
mod decide;
pub(super) mod first;
pub(in crate::service) mod history;
mod observe;
mod output;
mod recorded;
use super::*;
use crate::service::unbound;
use crate::{
    consumers::{self, LeaveStamp, Slot},
    context, delivery,
    hook_read::{self, Mode, Plan},
    hook_registration,
    settlement::Action as Write,
    stop_facts, stop_text, writer,
};
use squeal_hooks::WaitId;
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

/// A read that ended before any effect. Its evidence may have moved.
fn miss(error: io::Error) -> Miss {
    Miss {
        moved: hook_read::moved(&error),
        refusal: unavailable(error),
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

fn begin(
    ctx: &mut Live<'_>,
    step: &Step<'_>,
    owner: &hook_read::Owner<'_>,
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
    Ok(ctx.stop_policy(ext)?.wait_ms)
}

fn enter(
    ctx: &mut Live<'_>,
    step: &Step<'_>,
    turn: u64,
    wait: f64,
    leaving_at: Option<LeaveStamp>,
) -> Result<Option<FastState>> {
    match stop::enter(
        step.entry().harness,
        &step.prepare().event,
        ctx.pins.is_some(),
        turn,
        step.entry().clock.started(),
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
            absence: if ctx.pins.is_none() {
                Some(
                    writer::snapshot(ctx.scratch, StoreKind::Main, |tx| ctx.key.absence(tx))
                        .map_err(unavailable)?
                        .ok_or(Refusal::Conflict)?,
                )
            } else {
                None
            },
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
    owes: recorded::Owes,
    /// The first look of this Stop is still to come.
    first: bool,
    /// When the evidence of this attempt was compared with the disk last.
    proved: Option<Instant>,
    /// What the last attempt read for the news or the end.
    attempt: Option<arriving::Attempt>,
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
    prior: Option<unbound::Checkout<Box<Parked>, unbound::First>>,
    leave: Option<LeaveStamp>,
    #[cfg(test)] probe: Probe,
) -> Result<Reply> {
    let forked = matches!(step.prepare().event, Event::SubagentStop { fork: true, .. });
    if step.state_mut().is_none() && ctx.pins.is_some() && !forked {
        at_turn(ctx);
        ctx.recheck()?;
    }
    let mut owner = ctx.bind_owner(unavailable)?;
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
    // A Stop can itself be the first use. Park without a lease inside its
    // existing budget, leaving half a second for the read and vote.
    if ctx.engine()?.look_if_missed()
        && ctx.pins.is_some()
        && state.machine.ensure_if_stale()
        && step.entry().clock.now() + 500 < state.machine.deadline()
    {
        return step.pending(ctx, State::Fast(state), 25);
    }
    if ctx.pins.is_none() {
        if let Some(wait) = observe::grace(ctx, &owner, &step, &mut state)? {
            ctx.recheck()?;
            let slot = match prior {
                Some(slot) => slot,
                None => ctx.engine_source()?.absent.reserve_first(
                    first_key(ctx, step.entry().harness)?,
                    step.entry().clock.by(state.machine.deadline()),
                )?,
            };
            let id = slot.next_id()?;
            ctx.recheck()?;
            slot.publish_first(id.clone(), Box::new(step.park_first(state)))?;
            return Ok(Reply::Pending {
                wait: id,
                retry_ms: wait.retry_ms,
            });
        }
        ctx.recheck()?;
        if let Some(slot) = prior {
            slot.spend()?;
        }
        return first::register(ctx, &owner, step, state);
    }
    let mut driver = Driver::new(step, state, pin(ctx)?.turn());
    #[cfg(test)]
    {
        driver.probe = probe;
    }
    driver.may_owe();
    owner.start_stop_attempt();
    let mut reads = 0;
    loop {
        reads += 1;
        let cut = driver.cut(ctx);
        let by = reread::until(ctx, reads);
        let by = cut.map_or(by, |cut| by.min(cut));
        let next = match driver.observe(ctx, observe::Source::Live(&owner), by) {
            Ok(next) => next,
            Err(miss) => {
                if miss.moved
                    && let Some(reply) = driver.beside_runs(ctx, &owner)
                {
                    return Ok(reply);
                }
                let late = cut.is_some_and(|cut| Instant::now() >= cut);
                // The same phase again, from new evidence.
                let again = if late {
                    Err(miss.refusal)
                } else {
                    reread::again_until(ctx, miss, reads)
                };
                if let Err(refusal) = again {
                    if let Some(reply) = driver.recorded(ctx) {
                        return Ok(reply);
                    }
                    if !late {
                        return Err(refusal);
                    }
                    reads = 0;
                }
                owner.start_stop_attempt();
                continue;
            }
        };
        reads = 0;
        match next {
            Next::Pending(retry) => {
                return driver.step.pending(ctx, State::Fast(driver.state), retry);
            }
            Next::Tree(by) => {
                owner.start_stop_attempt();
                let end = driver.step.entry().clock.by(by).min(ctx.deadline);
                driver
                    .step
                    .cache_head(stop_facts::clean_head(ctx.scratch, ctx.env, end))?;
                ctx.recheck()?;
            }
            Next::Again(phase) => {
                // A guarded End miss must restart from new evidence, not
                // replay the very cut that lost the comparison.
                if driver.phase == Phase::Decide {
                    owner.start_stop_attempt();
                }
                if phase == Phase::Decide {
                    driver.owes = recorded::Owes::Nothing;
                }
                driver.phase = phase;
            }
            Next::Done(reply) => return Ok(reply),
        }
    }
}

fn first_key(ctx: &Live<'_>, harness: Harness) -> Result<unbound::First> {
    Ok(unbound::First {
        key: ctx.key.clone(),
        harness,
        epoch: ctx.engine_fence()?.absence_epoch(),
    })
}

pub(super) fn control(ctx: &mut Live<'_>, hook: &Hook, id: &WaitId) -> Result<Reply> {
    let table = &ctx.engine_source()?.absent;
    let key = first_key(ctx, hook.harness)?;
    if matches!(hook.action, Action::Cancel(_)) {
        table.cancel_first(&key, id)?;
        return Ok(Reply::Cancelled(id.clone()));
    }
    let (slot, parked) = table.poll_first(&key, id)?;
    let step = Step::resume(ctx, *parked)?;
    drive_step(
        ctx,
        step,
        Some(slot),
        None,
        #[cfg(test)]
        Probe::default(),
    )
}
