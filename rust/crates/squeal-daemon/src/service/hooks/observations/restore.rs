use super::*;
type Finished = (transfer::Retained, Authenticated, Instant);
pub(in crate::service) struct Reservation {
    slot: Slot,
    expiry_ns: u64,
    by: Instant,
}

impl Reservation {
    pub(in crate::service) fn deadline(&self) -> Instant {
        self.by
    }
}

impl Service {
    /// Reserve before the 220 burn. Keep this in that one challenge until
    /// Finish, cancellation or loss. No authority or receipt in the slot.
    pub(in crate::service) fn reserve_observer(
        &self,
        settings: &Settings,
        hook: &Hook,
        clock: &[u8],
        end: Instant,
    ) -> Result<super::Reservation> {
        let start = Instant::now();
        let clock = read_clock(clock).ok_or(Refusal::Invalid)?;
        let local = clock.resume(clock.origin_ns).map_err(unavailable)?;
        let window = Window::new(start, local.deadline.min(end)).ok_or(Refusal::Unavailable)?;
        let mut slot = self.observations.reserve(settings, hook, local.deadline)?;
        slot.await_finish(window.deadline())?;
        Ok(Reservation {
            slot,
            by: window.deadline(),
            expiry_ns: clock.expiry_ns().map_err(unavailable)?,
        })
    }

    pub(in crate::service) fn restore_observer(
        &self,
        mut reservation: Reservation,
        finished: Finished,
        end: Instant,
        encode: impl FnOnce(Option<Target>, Answer) -> Reply,
    ) -> Reply {
        let (retained, auth, by) = finished;
        let until =
            reservation
                .slot
                .finish(&self.observations, &retained.settings, &retained.hook)?;
        if retained
            .original
            .sample()
            .ok_or(Refusal::Conflict)?
            .expires_ns
            != reservation.expiry_ns
        {
            return Err(Refusal::Conflict);
        }
        self.slow_observation(
            &retained.settings,
            reservation.slot,
            Input::Restore(&retained, auth),
            end.min(by).min(until),
            encode,
        )
    }
}
