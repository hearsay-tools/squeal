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
    pub(super) deadline: Instant,
    // Only stamped Idle can be parked like Slow. Keep its absolute news cutoff.
    idle_news_by: Option<Instant>,
    // None during a projection. Keep the token cancellable but not reusable.
    state: Option<P>,
    // Provisional during checkout. Any intervening write vetoes the
    // observation, even if it finishes before the poll returns.
    may_yield: bool,
}

#[cfg(feature = "daemon-allocator")]
impl<P> Wait<P> {
    pub(super) fn pins(&self, now: Instant) -> bool {
        self.deadline > now && (self.state.is_none() || !self.may_yield)
    }
}

/// Owned state for one poll, not a lane, guard, transaction or reservation.
#[must_use]
pub struct Poll<P> {
    pin: Pin,
    id: WaitId,
    deadline: Instant,
    pub state: P,
    pub(crate) empty_idle: bool,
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
        self.park(pin, kind, bounded(deadline), state, None)
    }

    /// Private driver only: allow setup around the slow group budget or a
    /// terminal Claude timeout touch. Never extend the original entry bound.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn wait_until(
        &self,
        pin: &Pin,
        kind: WaitKind,
        deadline: Instant,
        state: P,
    ) -> Result<WaitId, Error> {
        let limit = Instant::now() + std::time::Duration::from_secs(3600);
        if kind == WaitKind::Fast
            || (kind == WaitKind::Idle
                && pin.identity().harness != squeal_hooks::Harness::ClaudeCode)
        {
            return Err(Error::Stale);
        }
        self.park(pin, kind, deadline.min(limit), state, None)
    }

    /// Only the direct, stamped Claude entry can leave an inert Idle token
    /// alongside a writer. It still competes for the one ordinary Idle slot.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn wait_stamped_idle(
        &self,
        pin: &Pin,
        deadline: Instant,
        news_by: Instant,
        state: P,
    ) -> Result<WaitId, Error> {
        if pin.identity().harness != squeal_hooks::Harness::ClaudeCode
            || pin.identity().agent != "main"
        {
            return Err(Error::Stale);
        }
        let limit = Instant::now() + std::time::Duration::from_secs(3600);
        self.park(
            pin,
            WaitKind::Idle,
            deadline.min(limit),
            state,
            Some(news_by),
        )
    }

    fn park(
        &self,
        pin: &Pin,
        kind: WaitKind,
        deadline: Instant,
        state: P,
        idle_news_by: Option<Instant>,
    ) -> Result<WaitId, Error> {
        let id = WaitId(token('w')?);
        self.access(pin, |slot| {
            // Slow and stamped Idle can meet a Fast End. Checkout still
            // excludes the writer, and a turn advance clears the wait.
            if slot.write.busy() && kind != WaitKind::Slow && idle_news_by.is_none() {
                return Err(Error::Busy);
            }
            timely(deadline)?;
            let now = Instant::now();
            slot.waits.retain(|w| w.deadline > now);
            if slot.waits.iter().any(|w| w.kind == kind) {
                return Err(Error::Busy);
            }
            slot.waits.push(Wait {
                id: id.clone(),
                kind,
                idle_news_by,
                deadline,
                state: Some(state),
                may_yield: false,
            });
            Ok(id)
        })
    }

    pub fn poll(&self, pin: &Pin, id: &WaitId) -> Result<Poll<P>, Error> {
        self.with_slot(pin, |slot| {
            let index = slot.wait_index(id)?;
            let wait = &mut slot.waits[index];
            let state = wait.state.take().ok_or(Error::Stale)?;
            wait.may_yield = wait.idle_news_by.is_some();
            Ok(Poll {
                pin: pin.clone(),
                id: id.clone(),
                deadline: wait.deadline,
                state,
                empty_idle: false,
            })
        })
    }

    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn stamped(&self, pin: &Pin, id: &WaitId) -> bool {
        self.access(pin, |slot| {
            Ok(slot.waits[slot.wait_index(id)?].idle_news_by.is_some())
        })
        .unwrap_or(false)
    }

    /// After a Busy checkout, rotate only parked Slow or stamped Idle. The
    /// writer may have finished since poll: a release keeps the same slot,
    /// an advance or revocation fails the pin. An ambiguous writer stays
    /// quarantined. No state leaves the gate and no deadline changes.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn defer_parked(
        &self,
        pin: &Pin,
        id: &WaitId,
    ) -> Result<(WaitId, Option<Instant>), Error> {
        let next = WaitId(token('w')?);
        self.access(pin, |slot| {
            let index = slot.wait_index(id)?;
            let wait = &mut slot.waits[index];
            if wait.kind != WaitKind::Slow && wait.idle_news_by.is_none() {
                return Err(Error::Busy);
            }
            if wait.state.is_none() {
                return Err(Error::Stale);
            }
            wait.id = next.clone();
            Ok((next, wait.idle_news_by))
        })
    }

    /// A stamped Idle waiter that lost a reply cannot name the token which
    /// still holds its slot. Drop only its own parked one, never a checkout
    /// or a different waiter's, before it parks again (032-398).
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn replace_idle(&self, pin: &Pin, own: impl Fn(&P) -> bool) -> Result<(), Error> {
        let _old = self.access(pin, |slot| {
            let index = slot
                .waits
                .iter()
                .position(|w| w.idle_news_by.is_some() && w.state.as_ref().is_some_and(&own));
            Ok(index.map(|i| slot.waits.swap_remove(i)))
        })?;
        Ok(())
    }

    /// Return Pending with the new token. Never sleep on the server.
    pub fn defer(&self, poll: Poll<P>) -> Result<WaitId, Error> {
        let next = WaitId(token('w')?);
        self.access(&poll.pin, |slot| {
            let index = slot.wait_index(&poll.id)?;
            // Returning only the machine has the same gate as first park.
            let wait = &mut slot.waits[index];
            if slot.write.busy() && wait.kind != WaitKind::Slow && wait.idle_news_by.is_none() {
                slot.waits.swap_remove(index);
                return Err(Error::Busy);
            }
            wait.id = next.clone();
            wait.state = Some(poll.state);
            wait.may_yield &= poll.empty_idle;
            Ok(next)
        })
    }

    /// Atomically take the wait and reserve delivery. A cancellation that won
    /// during projection cannot be turned into news. Busy ends this wait too.
    pub fn claim(&self, poll: Poll<P>, report_deadline: Instant) -> Result<Reservation, Error> {
        let id = ReportId(token('r')?);
        self.access(&poll.pin, |slot| {
            let index = slot.wait_index(&poll.id)?;
            let wait = slot.waits.swap_remove(index);
            if slot.write.busy() {
                return Err(Error::Busy);
            }
            slot.reserve(id, wait.deadline.min(report_deadline))
        })
    }

    /// End without a report. As for claim, check the pin again after projection.
    pub fn finish(&self, poll: Poll<P>) -> Result<(), Error> {
        self.cancel(&poll.pin, &poll.id)
    }

    pub fn cancel(&self, pin: &Pin, id: &WaitId) -> Result<(), Error> {
        // Removing a wait cannot authorize a submission or release the writer.
        let _old = self.access(pin, |slot| {
            let index = slot.wait_index(id)?;
            Ok(slot.waits.swap_remove(index))
        })?;
        Ok(())
    }
}

impl<E, P> Slot<E, P> {
    pub(super) fn begin_write(&mut self) {
        self.write = super::Write::Busy;
        // A later End can leave new scope on the same turn.
        for wait in &mut self.waits {
            wait.may_yield = false;
        }
    }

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
