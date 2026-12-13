//! The trusted join has already spent the one-use challenge. No byte decoding here.
use super::*;
use crate::observer_data::{Original, progress::Authenticated};

impl SlowObserver {
    /// Charge the policy machine separately (189). The table owns the literal
    /// settings and Prepare. The only other heap data are the generation and Git.
    pub(in crate::service) fn retention(&self) -> (&Slow, usize) {
        let git = self
            .head
            .as_ref()
            .and_then(Option::as_ref)
            .map_or(0, String::capacity);
        let bytes = size_of::<Self>()
            .saturating_add(self.stamp.generation.0.capacity())
            .saturating_add(git);
        (&self.seed.machine, bytes)
    }

    /// Private child only, after any issued Git probe and before first contact.
    pub(in crate::service) fn freeze(self, original: &Original, local: Local) -> Result<Vec<u8>> {
        original
            .freeze(self.seed.machine, self.accepted, self.head, local)
            .ok_or(Refusal::Conflict)
    }
}

impl Live<'_> {
    /// Build 207's issue material from the same bounded policy as eligibility.
    /// The caller still guards the actual turn in record_wait_issue.
    pub(in crate::service) fn slow_private_seed(
        &self,
        hook: &Hook,
        local: &Local,
        turn: &TurnStamp,
    ) -> Result<(SlowSeed, Original)> {
        if !matches!(self.fence, EventFence::Private(_))
            || self.pins.as_ref().is_none_or(|(c, _)| c != turn.consumer())
        {
            return Err(Refusal::Conflict);
        }
        let (seed, ext) = self.slow_inputs(hook, local)?;
        let original = Original::new(
            self.scratch.clone_id(),
            self.settings,
            hook,
            ext.policy(),
            turn,
            local.evidence,
        )
        .ok_or(Refusal::Invalid)?;
        Ok((seed, original))
    }

    /// Restore only after 207 finish, against the locally verified original.
    /// Immediately call history_slow or resume_slow under this same admission.
    /// The shorter challenge deadline applies to this Call, not future Polls.
    pub(in crate::service) fn restore_slow(
        &mut self,
        hook: &Hook,
        original: &Original,
        auth: Authenticated,
    ) -> Result<SlowObserver> {
        if matches!(self.fence, EventFence::Private(_)) {
            return Err(Refusal::Invalid);
        }
        let p = prepare(hook)?;
        let (consumer, _) = self.pins.as_ref().ok_or(Refusal::Conflict)?;
        let turn = writer::snapshot(self.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx))
            .map_err(unavailable)?;
        let stamp = turn.stamp(None);
        compare(self, hook, &stamp, None)?;
        // Before binding this checks only the actual handoff and required
        // policy. No decision or report is taken from this observation.
        let (resumed, policy) = observe(
            self,
            hook.harness,
            p,
            Mode::History(self.env),
            Plan::Facts,
            |s| {
                let facts = s.facts.as_ref().unwrap();
                let mut view = facts.view(None);
                view.endpoint = false;
                let resumed = auth
                    .restore(
                        original,
                        facts.guard.handoff(),
                        s.policy.unwrap().slow_wait_ms,
                        &view,
                        &facts.required(),
                    )
                    .ok_or(io::ErrorKind::InvalidData)?;
                let loaded = s.guard.external().policy();
                let current = Original::new(
                    self.scratch.clone_id(),
                    self.settings,
                    hook,
                    loaded,
                    &turn,
                    resumed.local.evidence,
                )
                .ok_or(io::ErrorKind::InvalidData)?;
                if current.binding() != original.binding() || !facts.fast.recorded {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                s.recheck()?;
                Ok((resumed, digest(loaded)))
            },
        )?;
        self.deadline = self.deadline.min(resumed.admit_by);
        compare(self, hook, &stamp, resumed.handoff)?;
        Ok(SlowObserver {
            seed: SlowSeed {
                clock: Clock::observer(&resumed.local),
                deadline: resumed.local.deadline,
                policy,
                machine: resumed.machine,
            },
            stamp,
            accepted: resumed.handoff,
            head: resumed.clean_head,
        })
    }
}
