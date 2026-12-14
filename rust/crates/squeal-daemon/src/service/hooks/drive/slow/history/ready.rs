//! The first Ready service resumes the original Prepare. The private pair
//! cannot have dispatched a group, so no list of names crosses the socket.
use super::*;

impl Live<'_> {
    pub(in crate::service) fn recorded_slow(
        &mut self,
        hook: &Hook,
        expected: &Stamp,
        clock: Clock,
        resume: &SlowResume,
    ) -> Result<SlowWait> {
        compare(self, hook, expected, None)?;
        let seed = self.slow_seed(hook, clock)?;
        if resume.policy != squeal_keys::digest::hex(&seed.policy) {
            return Err(Refusal::Conflict);
        }
        let mut state = seed.recorded(expected.clone());
        let Some(nonce) = &resume.handoff else {
            return Ok(state);
        };
        let stamp = handoff(self)?
            .filter(|s| s.nonce() == nonce)
            .ok_or(Refusal::Conflict)?;
        state.accepted = Some(stamp);
        // A private ReadTree completes outside the owner before redirecting.
        // Missing HEAD must stay missing, not trigger a second probe.
        state.head = Some(resume.clean_head.clone());
        let p = prepare_slow(hook)?;
        state.seed.machine = observe(
            self,
            hook.harness,
            p,
            Mode::History(self.env),
            Plan::Facts,
            |s| {
                check_policy(&s, Some(state.seed.policy))?;
                let facts = s.facts.as_ref().ok_or(io::ErrorKind::InvalidData)?;
                if !facts.fast.recorded || facts.guard.handoff() != Some(stamp) {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                let mut view = facts.view(None);
                view.endpoint = false;
                let required = facts.required();
                let wait = s.policy.ok_or(io::ErrorKind::InvalidData)?.slow_wait_ms;
                let handoff_ms = stamp.at() as u64;
                let phase = if let Some(since_ms) = resume.since_ms {
                    // No lint producer until Wave 9. Exclude lint-only names
                    // from dispatch, not evidence. Test names start unspent.
                    let mut asked = vec![];
                    if required.tests.is_empty() && wait >= 1.0 {
                        asked.extend(required.lint.iter().map(|name| name.to_string()));
                        asked.sort_unstable();
                        asked.dedup();
                    }
                    stop::SlowPhase::Groups {
                        handoff_ms,
                        since_ms,
                        down_since_ms: Some(since_ms),
                        asked,
                    }
                } else {
                    stop::SlowPhase::ReadTree { handoff_ms }
                };
                let progress = stop::SlowProgress {
                    harness: hook.harness,
                    started_ms: clock.started(),
                    last_ms: resume.since_ms.unwrap_or_else(|| clock.now()),
                    wait_bits: wait.to_bits(),
                    phase,
                };
                s.recheck()?;
                progress
                    .restore(
                        hook.harness,
                        clock.started(),
                        wait,
                        clock.now(),
                        &view,
                        &required,
                    )
                    .ok_or_else(|| io::ErrorKind::InvalidData.into())
            },
        )?;
        Ok(state)
    }
}
