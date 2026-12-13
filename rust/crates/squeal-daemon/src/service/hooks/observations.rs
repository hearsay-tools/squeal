//! 032-223. An unbound ID follows this service, not a retiring peer book.
//! Encode under the selected authority; publish only after its final check.
mod first;
mod output;
use super::*;
use crate::{
    observer_data::{clock::read_clock, progress::Authenticated},
    observer_proof::Window,
    observer_time::{Entry, Local},
    service::unbound,
    settlement,
    socket::native::{Prior, Route as Target, Stamp},
};
use drive::{SlowObserver, SlowStep};
use output::Candidate;
pub(in crate::service) use output::{Outcome, Output};
use squeal_hooks::{Event, Reply as Answer};
use std::{
    io,
    ops::ControlFlow::{Break, Continue},
};

pub(in crate::service) enum Progress {
    Slow(Box<SlowObserver>),
    Fast(peer_fast::Resume),
    First(first::First),
    Idle(peer_idle::IdleResume),
}

impl unbound::Progress for Progress {
    fn retained(&self) -> Result<unbound::Retained<'_>> {
        match self {
            Self::First(state) => Ok(unbound::Retained {
                slow: None,
                other_bytes: state.retained_bytes()?,
            }),
            Self::Fast(state) => Ok(unbound::Retained {
                slow: None,
                other_bytes: state.retained_bytes()?,
            }),
            Self::Idle(state) => Ok(unbound::Retained {
                slow: None,
                other_bytes: state.retention()?,
            }),
            Self::Slow(state) => {
                let (machine, other_bytes) = state.retention();
                Ok(unbound::Retained {
                    slow: Some(machine),
                    other_bytes: other_bytes
                        .checked_add(size_of::<Box<SlowObserver>>())
                        .ok_or(Refusal::TooLarge)?,
                })
            }
        }
    }
}

type Slot = unbound::Checkout<Progress>;
mod restore;
pub(in crate::service) use restore::Reservation;

enum Input<'a> {
    Start(&'a Stamp, &'a Local),
    Restore(&'a transfer::Retained, Authenticated),
    Continue(SlowObserver),
}

impl Input<'_> {
    fn admit(self, ctx: &mut Call<'_>, hook: &Hook) -> Result<SlowObserver> {
        match self {
            Self::Start(stamp, local) => record(ctx, hook, stamp, local),
            Self::Restore(retained, auth) => {
                retained.check(ctx)?;
                ctx.restore_slow(hook, &retained.original, auth)
            }
            Self::Continue(state) => Ok(state),
        }
    }
}

impl Service {
    /// A selection, never an admission. Recheck the ID or actual absence in
    /// event_encoded or HistoryAccess. A transition is not evidence of either.
    pub(in crate::service) fn observation_engine(
        &self,
        settings: &Settings,
        end: Instant,
    ) -> Result<Option<String>> {
        let selected = self.registry.lock().unwrap().engine(&settings.root, end)?;
        selected
            .map(|engine| {
                if engine.settings != *settings {
                    return Err(Refusal::Conflict);
                }
                Ok(engine.handle.incarnation().to_owned())
            })
            .transpose()
    }

    /// Only Admit(None, Expected) on the first Ready. Never after a prelude
    /// RecordWait, private issue, or any previous admission of this event.
    pub(in crate::service) fn peer_slow(
        &self,
        settings: &Settings,
        hook: &Hook,
        prior: &Prior,
        end: Instant,
        encode: impl FnOnce(Option<Target>, Answer) -> Reply,
    ) -> Reply {
        let (Action::Prepare(p), Prior::Expected(expected)) = (&hook.action, prior) else {
            return Err(Refusal::Invalid);
        };
        if p.generation.is_some()
            || hook.agent != "main"
            || !matches!(p.event, Event::StopSlow { guarded: false })
        {
            return Err(Refusal::Invalid);
        }
        let local = Entry::capture()
            .and_then(|e| e.start(p.started_ms))
            .map_err(unavailable)?;
        let slot = self.observations.reserve(settings, hook, local.deadline)?;
        self.slow_observation(settings, slot, Input::Start(expected, &local), end, encode)
    }

    /// Observe never reaches the history control path. Cancel can still win
    /// while a Poll is checked out, including during selection or Git.
    pub(in crate::service) fn observe(
        &self,
        settings: &Settings,
        hook: &Hook,
        end: Instant,
        encode: impl FnOnce(Option<Target>, Answer) -> Reply,
    ) -> Reply {
        self.registry.lock().unwrap().accepting(end)?;
        if let Action::Cancel(id) = &hook.action {
            self.observations.cancel(settings, hook)?;
            return encode(None, Answer::Cancelled(id.clone()));
        }
        let (slot, progress) = self.observations.poll(settings, hook)?;
        match progress {
            Progress::First(state) => {
                self.first_observation(settings, slot, Some(state), end, encode)
            }
            Progress::Fast(state) => {
                self.fast_observation(settings, slot, peer_fast::Input::Resume(state), end, encode)
            }
            Progress::Idle(state) => self.idle_observation(
                settings,
                slot,
                peer_idle::IdleInput::Resume(state),
                end,
                encode,
            ),
            Progress::Slow(state) => {
                self.slow_observation(settings, slot, Input::Continue(*state), end, encode)
            }
        }
    }

    pub(super) fn fast_observation(
        &self,
        settings: &Settings,
        slot: Slot,
        input: peer_fast::Input,
        end: Instant,
        encode: impl FnOnce(Option<Target>, Answer) -> Reply,
    ) -> Reply {
        let hook = slot.original().clone();
        let end = end.min(slot.expiry());
        let mut output = Candidate::new(slot, encode);
        let outcome = self.peer_fast_step(settings, &hook, input, end, &mut output)?;
        output.publish(outcome, Progress::Fast)
    }

    pub(super) fn idle_observation(
        &self,
        settings: &Settings,
        slot: Slot,
        input: peer_idle::IdleInput,
        end: Instant,
        encode: impl FnOnce(Option<Target>, Answer) -> Reply,
    ) -> Reply {
        let hook = slot.original().clone();
        let engine = match input {
            peer_idle::IdleInput::Expected(_) => None,
            peer_idle::IdleInput::Resume(_) => {
                self.observation_engine(settings, end.min(slot.expiry()))?
            }
        };
        let mut output = Candidate::new(slot, encode);
        let outcome =
            self.peer_idle_step(settings, &hook, input, engine.as_deref(), end, &mut output)?;
        output.publish(outcome, Progress::Idle)
    }

    fn slow_observation(
        &self,
        settings: &Settings,
        slot: Slot,
        mut input: Input<'_>,
        end: Instant,
        encode: impl FnOnce(Option<Target>, Answer) -> Reply,
    ) -> Reply {
        let hook = slot.original().clone();
        let end = end.min(slot.expiry());
        let mut output = Candidate::new(slot, encode);
        loop {
            // Admit(None) must still find a peer. Only after confirmed record
            // (or authenticated transfer) can this event bind the first engine.
            if !matches!(input, Input::Start(..))
                && let Some(id) = self.observation_engine(settings, end)?
            {
                let (slot, encode) = output.into_binding()?;
                return self.event_encoded(
                    &settings.root,
                    &id,
                    Some(settings),
                    &hook,
                    end,
                    |ctx| {
                        let state = input.admit(ctx, &hook)?;
                        let reply = ctx.resume_slow(&hook, state, || slot.spend().is_ok())?;
                        ctx.encode_engine(&hook, &id, reply, |target, reply| {
                            encode(Some(target), reply)
                        })
                    },
                );
            }
            let result = HistoryAccess(self).admit_with(
                settings,
                &hook,
                HistoryRequest::Prepare(None),
                None,
                end,
                |history| {
                    let ctx = history.call()?;
                    let state = input.admit(ctx, &hook)?;
                    let outcome = match ctx.history_slow(&hook, state, || output.win(), None)? {
                        SlowStep::Done(reply) => {
                            Break(output.answer(Target::History(history.epoch().into()), reply)?)
                        }
                        SlowStep::Delay(state, delay) => {
                            let ms = delay.as_millis().try_into().map_err(|_| Refusal::Invalid)?;
                            Continue((state, output.delay(ms)?))
                        }
                        SlowStep::Tree(tree, by) => return Ok(Continue((tree, by))),
                    };
                    Ok(Break(outcome))
                },
            )?;
            let (tree, by) = match result {
                Break(outcome) => {
                    return output.publish(outcome, |state| Progress::Slow(Box::new(state)));
                }
                Continue(probe) => probe,
            };
            let git = hook_presence::Git {
                scratch: &self.scratch,
                settings,
            };
            let head = match git.clean_head(by.min(end)) {
                Ok(head) => head,
                Err(e) if e.kind() == io::ErrorKind::TimedOut => None,
                Err(e) => return Err(unavailable(e)),
            };
            input = Input::Continue(tree.complete(head)?);
        }
    }
}

fn record(
    ctx: &mut Call<'_>,
    hook: &Hook,
    expected: &Stamp,
    local: &Local,
) -> Result<SlowObserver> {
    ctx.owner.exclusive(ctx.deadline, || {
        ctx.recheck()?;
        let (consumer, pin) = ctx.pins.as_ref().ok_or(Refusal::Conflict)?;
        let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx))
            .map_err(unavailable)?;
        if turn.stamp(None) != *expected {
            return Err(Refusal::Conflict);
        }
        let seed = ctx.slow_seed(hook, local)?;
        let guard = ctx.main_guard()?;
        let (next, stamp) = ctx
            .book
            .record_wait_stamped(pin, &turn, ctx.deadline, move |tx| guard.revalidate(tx))
            .map_err(|e| match e {
                settlement::Error::Busy => Refusal::Busy,
                settlement::Error::Stale => Refusal::Conflict,
                settlement::Error::RolledBack => Refusal::Failed,
                _ => Refusal::Unavailable,
            })?;
        ctx.advance(next)?;
        Ok(seed.recorded(stamp))
    })
}
