use super::{Authority, Error, Pin, Reservation, Slot, bounded, timely, token};
use squeal_hooks::{ReportId, WaitId};
use std::time::Instant;

/// The two Stop entries may need one another before either prepares news.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WaitKind {
    Fast,
    Slow,
    Idle,
}

pub(super) struct Wait<P> {
    id: WaitId,
    kind: WaitKind,
    deadline: Instant,
    // None during a projection. Keep the token cancellable but not reusable.
    state: Option<P>,
}

/// Owned state for one poll, not a lane, guard, transaction or reservation.
#[must_use]
pub struct Poll<P> {
    pin: Pin,
    id: WaitId,
    deadline: Instant,
    pub state: P,
}

impl<P> Poll<P> {
    pub fn deadline(&self) -> Instant {
        self.deadline
    }
}

impl<E, P> Authority<E, P> {
    /// `deadline` is the original entry budget, not the socket call's deadline.
    pub fn wait(
        &self,
        pin: &Pin,
        kind: WaitKind,
        deadline: Instant,
        state: P,
    ) -> Result<WaitId, Error> {
        let id = WaitId(token('w')?);
        let deadline = bounded(deadline);
        self.with_slot(pin, |slot| {
            timely(deadline)?;
            let now = Instant::now();
            slot.waits.retain(|w| w.deadline > now);
            if slot.waits.iter().any(|w| w.kind == kind) {
                return Err(Error::Busy);
            }
            slot.waits.push(Wait {
                id: id.clone(),
                kind,
                deadline,
                state: Some(state),
            });
            Ok(id)
        })
    }

    pub fn poll(&self, pin: &Pin, id: &WaitId) -> Result<Poll<P>, Error> {
        self.with_slot(pin, |slot| {
            let index = slot.wait_index(id)?;
            let wait = &mut slot.waits[index];
            Ok(Poll {
                pin: pin.clone(),
                id: id.clone(),
                deadline: wait.deadline,
                state: wait.state.take().ok_or(Error::Stale)?,
            })
        })
    }

    /// Return Pending with the new token. Never sleep on the server.
    pub fn defer(&self, poll: Poll<P>) -> Result<WaitId, Error> {
        let next = WaitId(token('w')?);
        self.with_slot(&poll.pin, |slot| {
            let index = slot.wait_index(&poll.id)?;
            let wait = &mut slot.waits[index];
            wait.id = next.clone();
            wait.state = Some(poll.state);
            Ok(next)
        })
    }

    /// Atomically take the wait and reserve delivery. A cancellation that won
    /// during projection cannot be turned into news. Busy ends this wait too.
    pub fn claim(&self, poll: Poll<P>, report_deadline: Instant) -> Result<Reservation, Error> {
        let id = ReportId(token('r')?);
        self.with_slot(&poll.pin, |slot| {
            let index = slot.wait_index(&poll.id)?;
            let wait = slot.waits.swap_remove(index);
            slot.reserve(id, wait.deadline.min(report_deadline))
        })
    }

    /// End without a report. As for claim, check the pin again after projection.
    pub fn finish(&self, poll: Poll<P>) -> Result<(), Error> {
        self.cancel(&poll.pin, &poll.id)
    }

    pub fn cancel(&self, pin: &Pin, id: &WaitId) -> Result<(), Error> {
        let _old = self.with_slot(pin, |slot| {
            let index = slot.wait_index(id)?;
            Ok(slot.waits.swap_remove(index))
        })?;
        Ok(())
    }
}

impl<E, P> Slot<E, P> {
    fn wait_index(&self, id: &WaitId) -> Result<usize, Error> {
        let index = self
            .waits
            .iter()
            .position(|w| w.id == *id)
            .ok_or(Error::Stale)?;
        timely(self.waits[index].deadline)?;
        Ok(index)
    }
}
