//! Fast Stop and shim settlement. Polls retain policy state, never a lease.
mod decide;
mod output;
use super::*;
use crate::{
    consumers::{self, Slot},
    context, delivery,
    hook_read::{self, Mode, Plan},
    hook_registration, hook_view,
    settlement::Action as Write,
    stop_facts, stop_text, writer,
};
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

fn leaving(c: &consumers::Pin, tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<Option<i64>> {
    c.read(tx, Slot::Leaving)?
        .stored()
        .map(|v| v["at"].as_i64().ok_or(rusqlite::Error::InvalidQuery))
        .transpose()
}

fn mark(ctx: &mut Live<'_>) -> Result<i64> {
    let c = consumer(ctx)?.clone();
    if let Some(at) =
        writer::snapshot(ctx.scratch, StoreKind::Main, |tx| leaving(&c, tx)).map_err(unavailable)?
    {
        return Ok(at);
    }
    let at = now()?;
    immediate(ctx, Write::Leaving(Some(at)), move |tx| {
        Ok(leaving(&c, tx)?.is_none())
    })?
    .done()?;
    Ok(at)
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
) -> Result<Option<FastState>> {
    let event = &step.prepare().event;
    let registered = ctx.pins.is_some();
    let fork = matches!(event, Event::SubagentStop { fork: true, .. });
    let leaving_at = if registered && matches!(event, Event::SubagentStop { fork: false, .. }) {
        Some(mark(ctx)?)
    } else {
        None
    };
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
        let sides = hook_registration::sides(ext.policy())?;
        stop_facts::Policy::read(ctx.env, &ext, &sides)
            .map_err(|_| Refusal::Failed)?
            .wait_ms
    };
    let turn = ctx.pins.as_ref().map_or(0, |(_, p)| p.turn());
    match stop::enter(
        step.harness(),
        event,
        registered,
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
        stop::Entry::Fast(machine) => {
            // Both the observation and a parked poll require this exact pin.
            let registration = if registered {
                None
            } else {
                register(ctx, step)?
            };
            Ok(Some(FastState {
                machine,
                leaving_at,
                registration,
            }))
        }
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
}

pub(super) fn run(ctx: &mut Live<'_>, mut step: Step<'_>) -> Result<Reply> {
    let owner = hook_view::Owner::bind(
        ctx.scratch,
        ctx.handle,
        ctx.settings,
        ctx.handle.incarnation(),
    )
    .map_err(unavailable)?;
    let generation = ctx.pins.as_ref().map(|(c, _)| c.generation().clone());
    let state = match step.take_fast()? {
        Some(state) => state,
        None => match begin(ctx, &step, &owner)? {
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
    let phase = if state.machine.ensure_if_stale() {
        Phase::Precheck
    } else {
        Phase::Decide
    };
    let mut driver = Driver {
        state,
        phase,
        turn: pin(ctx)?.turn(),
        step,
        pi: None,
        debt: None,
    };
    loop {
        match driver.observe(ctx, &owner)? {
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

impl Driver<'_> {
    fn observe(&mut self, ctx: &mut Live<'_>, owner: &hook_view::Owner<'_>) -> Result<Next> {
        let lease = if self.phase == Phase::Precheck {
            None
        } else if self.phase == Phase::Decide && self.state.machine.ensure_if_stale() {
            Some(reserve(ctx)?)
        } else {
            Some(self.step.claim(ctx)?)
        };
        let c = consumer(ctx)?.clone();
        let command = self.step.prepare().command.clone();
        let process = self.step.prepare().process.clone();
        let req = hook_read::Request {
            pin: &c,
            turn: pin(ctx)?.turn(),
            harness: self.step.harness(),
            endpoint: true,
            process: process.as_ref(),
            command: &command,
            at: now()?,
            end: ctx.deadline,
        };
        let plan = if self.phase == Phase::News {
            Plan::Both(hook_read::News {
                event: context::Event::Stop,
                edited: false,
                at_revision: None,
                handed: self.step.handed().then_some(c.generation()),
            })
        } else {
            Plan::Facts
        };
        let presence = ctx.presence()?;
        let started = presence.started;
        // Inspection may only delay preparation. Never use it to deliver or end.
        let mode = if self.phase == Phase::Precheck && ctx.handle.last().is_ok_and(|o| o.running) {
            Mode::Pending(owner)
        } else {
            Mode::Fresh(owner)
        };
        req.observe(ctx.scratch, mode, presence, plan, |cut| {
            if self.phase != Phase::Precheck {
                cut.recheck()?;
                if !ctx.presence().is_ok_and(|p| p.started == started) {
                    return Ok(Err(Refusal::Conflict));
                }
            }
            Ok(self.decide(ctx, lease, cut))
        })
        .map_err(unavailable)?
    }
}
