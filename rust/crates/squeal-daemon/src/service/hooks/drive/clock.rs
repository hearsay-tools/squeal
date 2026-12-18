use super::*;

#[derive(Clone, Copy)]
pub(in crate::service) struct Clock {
    started: u64,
    epoch: u64,
    anchor: Instant,
}

impl Clock {
    pub(in crate::service) fn slow(hook: &Hook) -> Result<Self> {
        let p = prepare_slow(hook)?;
        let anchor = Instant::now();
        let clock = Self::new(p.started_ms, now()?, anchor)?;
        if clock.slow_deadline() <= anchor {
            return Err(Refusal::Unavailable);
        }
        Ok(clock)
    }
    pub(in crate::service) fn slow_deadline(self) -> Instant {
        self.by(self.started.saturating_add(3_600_000))
    }
    pub(super) fn new(started: i64, epoch: i64, anchor: Instant) -> Result<Self> {
        let started = u64::try_from(started).map_err(|_| Refusal::Invalid)?;
        let epoch = u64::try_from(epoch).map_err(|_| Refusal::Failed)?;
        Ok(Self {
            started: started.min(epoch),
            epoch,
            anchor,
        })
    }
    pub(in crate::service) fn started(self) -> u64 {
        self.started
    }
    pub(in crate::service) fn now(self) -> u64 {
        #[cfg(all(test, feature = "daemon-allocator"))]
        if let Some(ms) = crate::service::private::grace::ELAPSED.get() {
            return self.started.saturating_add(ms);
        }
        #[cfg(test)]
        if let Some(at) = crate::service::faults::peer_clock::instant() {
            return self.epoch + at.duration_since(self.anchor).as_millis() as u64;
        }
        self.epoch
            .saturating_add(self.anchor.elapsed().as_millis() as u64)
    }
    pub(in crate::service) fn by(self, epoch_ms: u64) -> Instant {
        self.anchor + Duration::from_millis(epoch_ms.saturating_sub(self.epoch).min(3_600_000))
    }
    pub(super) fn limit(self, harness: Harness, event: &Event) -> Option<Instant> {
        let ms = match event {
            Event::Stop { guarded: false, .. } | Event::SubagentStop { .. } | Event::Settle => {
                2_000
            }
            Event::StopSlow { .. } => return Some(self.slow_deadline()),
            // Claude alone has a final timeout touch outside the news window.
            Event::Wait { timeout_ms } => {
                u64::from(*timeout_ms)
                    + if harness == Harness::ClaudeCode {
                        2000
                    } else {
                        0
                    }
            }
            _ => return None,
        };
        Some(self.by(self.started.saturating_add(ms)))
    }

    // The socket deadline bounds a single observation, not the next poll.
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

#[test]
fn clock_charges_setup_and_never_uses_a_future_entry_as_credit() {
    let at = Instant::now();
    let fast = Event::Stop {
        active: false,
        guarded: false,
    };
    let wait = Event::Wait {
        timeout_ms: squeal_hooks::MAX_WAIT_MS,
    };
    let by = |ms| Some(at + Duration::from_millis(ms));
    let delayed = Clock::new(1000, 2500, at).unwrap();
    assert_eq!(delayed.limit(Harness::ClaudeCode, &fast), by(500));
    assert_eq!(delayed.limit(Harness::Pi, &wait), by(3_538_500));
    assert_eq!(delayed.limit(Harness::ClaudeCode, &wait), by(3_540_500));
    let future = Clock::new(3000, 2500, at).unwrap();
    assert_eq!(future.started(), 2500);
    assert_eq!(future.limit(Harness::Codex, &fast), by(2000));
    assert_eq!(
        future.limit(Harness::Codex, &Event::StopSlow { guarded: false }),
        by(3_600_000)
    );
}
