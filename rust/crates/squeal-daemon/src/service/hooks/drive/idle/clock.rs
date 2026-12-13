//! Carry the original monotonic entry into the live book. A socket call's
//! deadline bounds only that step, not the next client's poll.
use super::*;

impl Clock {
    pub(in crate::service) fn idle(prepare: &Prepare) -> Result<(Self, Instant)> {
        let anchor = Instant::now();
        let clock = Self::new(prepare.started_ms, now()?, anchor)?;
        let expiry = clock
            .limit(Harness::ClaudeCode, &prepare.event)
            .ok_or(Refusal::Invalid)?;
        crate::service::registry::check(expiry)?;
        Ok((clock, expiry))
    }
}

impl<'a> Step<'a> {
    pub(in crate::service) fn resume_unbound(
        ctx: &mut Live<'a>,
        hook: &Hook,
        clock: Clock,
        deadline: Instant,
    ) -> Result<Self> {
        let Action::Prepare(prepare) = &hook.action else {
            return Err(Refusal::Invalid);
        };
        ctx.deadline = ctx.deadline.min(deadline);
        ctx.recheck()?;
        Ok(Self {
            entry: Entry {
                harness: hook.harness,
                prepare: prepare.clone(),
                handed: false,
                kept: false,
                clock,
                deadline,
                clean_head: None,
                slow_policy: None,
            },
            state: None,
            checkout: None,
            poll: None,
            won: true,
        })
    }

    pub(in crate::service) fn bind_idle_policy(&mut self, policy: [u8; 32]) {
        self.entry.slow_policy = Some(policy);
    }
}
