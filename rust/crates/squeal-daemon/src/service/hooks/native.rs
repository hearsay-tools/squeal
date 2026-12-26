//! Tag 12 after socket validation. A target is a requirement, not a hint.
//! Keep the original route through encoding. No retry or output wait here.
mod admission;
use super::*;
use crate::service::preflight::Launch;
use crate::socket::native::{Operation, Prior, Reply as NativeReply, Route as Target};
use squeal_hooks::{Event, Reply as HookReply};
use std::sync::{Mutex, MutexGuard};

enum Compared {
    Quiet(Option<consumers::LeaveStamp>),
    Writing,
}

fn first_slow(hook: &Hook) -> bool {
    matches!(&hook.action, Action::Prepare(p) if matches!(p.event, Event::StopSlow { guarded: false }))
}

fn paired_stop(hook: &Hook) -> bool {
    matches!(hook.harness, Harness::ClaudeCode | Harness::Codex)
        && matches!(&hook.action, Action::Prepare(p) if matches!(p.event,
            Event::Stop { guarded: false, .. } | Event::StopSlow { guarded: false }))
}

pub(super) fn stop_turn(gate: &Mutex<()>, end: Instant) -> Result<MutexGuard<'_, ()>> {
    crate::service::in_turn(end, || {
        gate.try_lock().map_err(|_| {
            #[cfg(test)]
            if let Some(waiting) = crate::lifecycle::PIN_WAIT.take() {
                waiting.send(()).unwrap();
            }
            Refusal::Busy
        })
    })
}

impl Service {
    pub(in crate::service) fn native(
        &self,
        settings: &Settings,
        op: &Operation,
        hook: &Hook,
        end: Instant,
    ) -> Reply {
        let encode = |route, reply| NativeReply::Hook { route, reply }.encode(op, hook);
        let observation =
            |route: Option<Target>, reply| encode(route.unwrap_or(Target::Unbound), reply);
        match op {
            Operation::ResumeSlow { expected, resume } => {
                self.ready_slow(settings, hook, expected, resume, end, observation)
            }
            Operation::Observe => self.observe(settings, hook, end, observation),
            Operation::Admit {
                engine: Some(id),
                prior,
            } if admission::direct(hook, prior) => {
                self.admit_idle(settings, id, hook, prior, end, encode)
            }
            Operation::Admit {
                engine: Some(id),
                prior,
            } => {
                let engine = self
                    .registry
                    .lock()
                    .unwrap()
                    .active(&settings.root, id, end)?;
                self.drive_engine(engine, Some(settings), hook, Some(prior), end, |ctx| {
                    // Slow's RecordWait can refuse Fast at either comparison or
                    // claim (032-934). Take turns for this consumer's first step
                    // only. A later vote takes its own turn after output.
                    let stop = match &ctx.pins {
                        Some((_, pin)) if paired_stop(hook) => {
                            Some(ctx.book.stop_step(pin).map_err(refusal)?)
                        }
                        _ => None,
                    };
                    let _step = stop
                        .as_deref()
                        .map(|gate| stop_turn(gate, end))
                        .transpose()?;
                    let reply = ctx.admit_native(hook, prior)?;
                    ctx.encode_engine(hook, id, reply, encode)
                })
            }
            Operation::Admit {
                engine: None,
                prior,
            } => {
                if let (Prior::Missing, Action::Prepare(p)) = (prior, &hook.action)
                    && matches!(p.event, Event::Stop { guarded: false, .. })
                {
                    let expiry = peer_fast::expiry(hook, end)?;
                    let slot = self.observations.reserve(settings, hook, expiry)?;
                    return self.first_observation(settings, slot, None, end, observation);
                }
                if let (Prior::Expected(stamp), Action::Prepare(p)) = (prior, &hook.action) {
                    match p.event {
                        Event::StopSlow { guarded: false } => {
                            return self.peer_slow(settings, hook, prior, end, observation);
                        }
                        Event::Stop { guarded: false, .. } | Event::SubagentStop { .. } => {
                            let expiry = peer_fast::expiry(hook, end)?;
                            let slot = self.observations.reserve(settings, hook, expiry)?;
                            return self.fast_observation(
                                settings,
                                slot,
                                peer_fast::Input::expected(prior)?,
                                end,
                                observation,
                            );
                        }
                        Event::Wait { .. } => {
                            let input = peer_idle::IdleInput::expected(hook, stamp)?;
                            let slot = self.observations.reserve(settings, hook, input.expiry())?;
                            return self.idle_observation(settings, slot, input, end, observation);
                        }
                        _ => (),
                    }
                }
                HistoryAccess(self).admit(
                    settings,
                    hook,
                    HistoryRequest::Prepare(None),
                    end,
                    |history| {
                        let reply = history.call()?.admit_native(hook, prior)?;
                        encode(Target::History(history.epoch().into()), reply)
                    },
                )
            }
            Operation::Control { epoch } => HistoryAccess(self).admit(
                settings,
                hook,
                HistoryRequest::Bound(epoch),
                end,
                |history| {
                    let reply = drive(history.call()?, hook)?;
                    encode(Target::History(history.epoch().into()), reply)
                },
            ),
            Operation::Preflight
            | Operation::EnginePreflight(_)
            | Operation::Leave { .. }
            | Operation::RecordWait { .. } => {
                let engine = op.engine();
                let launch = if matches!(op, Operation::Preflight | Operation::EnginePreflight(_)) {
                    Some(self.preflight(settings, hook, engine, end)?)
                } else {
                    None
                };
                let run =
                    |ctx: &mut Call<'_>| ctx.native_prelude(hook, op, launch)?.encode(op, hook);
                match engine {
                    Some(id) => {
                        self.event_encoded(&settings.root, id, Some(settings), hook, end, run)
                    }
                    None => HistoryAccess(self).admit(
                        settings,
                        hook,
                        HistoryRequest::Prepare(None),
                        end,
                        |history| run(history.call()?),
                    ),
                }
            }
            Operation::PrivateVerdict => Err(Refusal::Invalid),
        }
    }
}

impl Call<'_> {
    /// Consume the launch proof only inside the actual owner. A stamped
    /// mutation never runs Git or supplies permission to launch.
    pub(in crate::service) fn native_prelude(
        &mut self,
        hook: &Hook,
        op: &Operation,
        launch: Option<Launch>,
    ) -> Result<NativeReply> {
        let eligible = match (op, launch) {
            (Operation::Preflight | Operation::EnginePreflight(_), Some(proof))
                if proof.engine() == op.engine() =>
            {
                proof.eligible(self)?
            }
            (Operation::Leave { .. } | Operation::RecordWait { .. }, None) => false,
            _ => return Err(Refusal::Invalid),
        };
        self.prelude(hook, op, eligible)
    }

    pub(super) fn encode_engine(
        &self,
        hook: &Hook,
        id: &str,
        reply: HookReply,
        encode: impl FnOnce(Target, HookReply) -> Reply,
    ) -> Reply {
        // 156 allows a Slow park alongside Fast End. A parked token
        // authorizes no read or effect. Do not lose it to Busy after
        // parking. event_encoded still checks the exact pin and engine.
        let parked = first_slow(hook) && matches!(reply, HookReply::Pending { .. });
        let encoded = encode(Target::Engine(id.into()), reply)?;
        if !parked {
            self.check_quiescent()?;
        }
        Ok(encoded)
    }

    fn check_quiescent(&self) -> Result<()> {
        if let Some((_, pin)) = &self.pins {
            self.book.quiescent(pin).map_err(refusal)?;
        }
        Ok(())
    }

    pub(in crate::service) fn compare_native_prior(
        &self,
        hook: &Hook,
        prior: &Prior,
    ) -> Result<Option<consumers::LeaveStamp>> {
        match self.compare_for_entry(hook, prior)? {
            Compared::Quiet(mark) => Ok(mark),
            Compared::Writing => Err(Refusal::Busy),
        }
    }

    fn compare_for_entry(&self, hook: &Hook, prior: &Prior) -> Result<Compared> {
        // Never bind after reading durable evidence. Lifecycle movement in
        // the gap since resolution must invalidate this same pin or absence.
        let compare = || {
            self.recheck()?;
            #[cfg(test)]
            if let Some(probe) = crate::lifecycle::PIN_ENTER.take() {
                probe();
            }
            let local = self.pins.as_ref().map(|(c, _)| c);
            let mark = writer::snapshot(self.scratch, StoreKind::Main, |tx| {
                Ok(consumers::compare_prior(tx, &self.key, local, hook, prior))
            })
            .map_err(unavailable)?
            .map_err(|error| match error {
                rusqlite::Error::QueryReturnedNoRows => Refusal::Conflict,
                _ => Refusal::Failed,
            })?;
            let comparison = match self.check_quiescent() {
                Ok(()) => Compared::Quiet(mark),
                Err(Refusal::Busy) => Compared::Writing,
                Err(error) => return Err(error),
            };
            self.recheck()?;
            Ok(comparison)
        };
        // A live prior is another requester read, not a lifecycle mutation.
        // Bind has released its slot; release this one before driving too.
        if self.history.is_none() {
            self.owner.live_requester(self.deadline, compare)
        } else {
            self.owner.exclusive(self.deadline, compare)
        }
    }

    /// One validated Admit, also inside Private::with_call. The outer owner
    /// encodes the result and rechecks the fence before leaving its scope.
    pub(crate) fn admit_native(&mut self, hook: &Hook, prior: &Prior) -> Result<HookReply> {
        // First entry creates the wait. compare_prior requires an existing
        // record for resumption, so only this entry compares without it.
        if self.history.is_none() && first_slow(hook) {
            return self.direct_slow(hook, prior);
        }
        let leave = self.compare_native_prior(hook, prior)?;
        let (Action::Prepare(p) | Action::PrepareKept(p)) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        let reply = if self.history.is_some() {
            // Collect the original paired seed separately. Only immediate
            // drivers can run here: no Git or polling under the lifetime.
            if matches!(prior, Prior::Paired) {
                let step = drive::Step::take(self, hook)?;
                step.paired(self, matches!(hook.action, Action::PrepareKept(_)))?
            } else {
                match p.event {
                    Event::Before { .. }
                    | Event::Prompt { .. }
                    | Event::PreInvocation { .. }
                    | Event::PostToolBatch { .. }
                    | Event::PostToolUse
                    | Event::Interrupt
                    | Event::EndTurn { .. }
                    | Event::Stop { guarded: true, .. } => drive(self, hook)?,
                    _ => return Err(Refusal::Unavailable),
                }
            }
        } else {
            match p.event {
                Event::SubagentStop { fork: false, .. } => {
                    let mark = leave.ok_or(Refusal::Conflict)?;
                    let step = drive::Step::take(self, hook)?;
                    self.fast_after_leave(step, mark)?
                }
                Event::StopSlow { guarded: false } => return Err(Refusal::Invalid),
                _ => drive(self, hook)?,
            }
        };
        self.recheck()?;
        self.check_quiescent()?;
        Ok(reply)
    }
}
