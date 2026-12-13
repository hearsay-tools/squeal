//! Tag 12 after socket validation. A target is a requirement, not a hint.
//! Keep the original route through encoding. No retry or output wait here.
use super::*;
use crate::socket::native::{Operation, Prior, Reply as NativeReply, Route as Target};
use squeal_hooks::{Event, Reply as HookReply};

impl Service {
    pub(in crate::service) fn native(
        &self,
        settings: &Settings,
        op: &Operation,
        hook: &Hook,
        end: Instant,
    ) -> Reply {
        match op {
            Operation::Admit {
                engine: Some(id),
                prior,
            } => self.event_encoded(&settings.root, id, Some(settings), hook, end, |ctx| {
                let reply = ctx.admit_native(hook, prior)?;
                let encoded = NativeReply::Hook {
                    route: Target::Engine(id.clone()),
                    reply,
                }
                .encode(op, hook)?;
                ctx.quiet_pin()?;
                Ok(encoded)
            }),
            Operation::Admit {
                engine: None,
                prior,
            } => HistoryAccess(self).admit(
                settings,
                hook,
                HistoryRequest::Prepare(None),
                end,
                |history| {
                    let reply = history.call()?.admit_native(hook, prior)?;
                    NativeReply::Hook {
                        route: Target::History(history.epoch().into()),
                        reply,
                    }
                    .encode(op, hook)
                },
            ),
            Operation::Control { epoch } => HistoryAccess(self).admit(
                settings,
                hook,
                HistoryRequest::Bound(epoch),
                end,
                |history| {
                    let reply = drive(history.call()?, hook)?;
                    NativeReply::Hook {
                        route: Target::History(history.epoch().into()),
                        reply,
                    }
                    .encode(op, hook)
                },
            ),
            // Launch eligibility and stamped preludes are separate operations.
            Operation::Preflight | Operation::Leave | Operation::RecordWait => {
                Err(Refusal::Unavailable)
            }
            Operation::PrivateVerdict => Err(Refusal::Invalid),
        }
    }
}

impl Call<'_> {
    fn quiet_pin(&self) -> Result<()> {
        if let Some((_, pin)) = &self.pins {
            self.book.quiescent(pin).map_err(refusal)?;
        }
        Ok(())
    }

    /// One validated Admit, also inside Private::with_call. The outer owner
    /// encodes the result and rechecks the fence before leaving its scope.
    pub(crate) fn admit_native(&mut self, hook: &Hook, prior: &Prior) -> Result<HookReply> {
        // Never bind after reading durable evidence. Lifecycle movement in
        // the gap since resolution must invalidate this same pin or absence.
        let leave = self.owner.exclusive(self.deadline, || {
            self.recheck()?;
            let local = self.pins.as_ref().map(|(c, _)| c);
            let mark = writer::snapshot(self.scratch, StoreKind::Main, |tx| {
                Ok(consumers::compare_prior(tx, &self.key, local, hook, prior))
            })
            .map_err(unavailable)?
            .map_err(|error| match error {
                rusqlite::Error::QueryReturnedNoRows => Refusal::Conflict,
                _ => Refusal::Failed,
            })?;
            self.quiet_pin()?;
            self.recheck()?;
            Ok(mark)
        })?;

        let reply = if self.history.is_some() {
            // Paired collection reads the retained seed without any engine
            // work. No ordinary decisions, polls or Git under private lifetime.
            if !matches!(prior, Prior::Paired) {
                return Err(Refusal::Unavailable);
            }
            let step = drive::Step::take(self, hook)?;
            step.paired(self, matches!(hook.action, Action::PrepareKept(_)))?
        } else {
            let (Action::Prepare(p) | Action::PrepareKept(p)) = &hook.action else {
                return Err(Refusal::Invalid);
            };
            match p.event {
                Event::SubagentStop { fork: false, .. } => {
                    let mark = leave.ok_or(Refusal::Conflict)?;
                    let step = drive::Step::take(self, hook)?;
                    self.fast_after_leave(step, mark)?
                }
                // The ordinary Slow driver would write RecordWait again.
                Event::StopSlow { guarded: false } => return Err(Refusal::Unavailable),
                _ => drive(self, hook)?,
            }
        };
        self.recheck()?;
        self.quiet_pin()?;
        Ok(reply)
    }
}
