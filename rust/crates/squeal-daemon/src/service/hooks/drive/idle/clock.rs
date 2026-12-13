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
