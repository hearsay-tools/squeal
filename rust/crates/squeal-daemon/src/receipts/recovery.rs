//! Only an ordinary silent Main submitter can leave this kind of quarantine.
//! Keep the slot occupied even if a barrier, read or second admission fails.
use super::{Authority, Error, Pin, Route, Write, timely};
use crate::writer::{Completion, Rejected};
use squeal_hooks::{Generation, Hook};
use std::{sync::Arc, time::Instant};

/// Keep the first observation across interrupted attempts. Even an
/// unstamped preflight cannot adopt later movement on a quarantined slot.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Saved {
    pub registered_at: i64,
    pub epoch: u64,
    pub holds: i64,
}

pub(crate) enum Ordinary<'a, E, P> {
    Bound(Pin),
    Lost(Candidate<'a, E, P>),
}

pub(crate) struct Candidate<'a, E, P> {
    book: &'a Authority<E, P>,
    pin: Pin,
}

pub(crate) struct Recovery<'a, E, P>(Candidate<'a, E, P>, Saved);
pub(crate) struct Drained<'a, E, P>(Recovery<'a, E, P>);

impl<E, P> Authority<E, P> {
    /// A candidate cannot be used as a receipt. In particular a failed drain
    /// must never allow resolve, fallback enrollment or a new parked wait.
    pub(crate) fn ordinary(
        &self,
        route: &Route,
        who: Hook<Generation>,
    ) -> Result<Ordinary<'_, E, P>, Error> {
        let found = self.lookup(route, &who, |slot| match slot.write {
            Write::LostSilent | Write::Fenced(_) => Ok(Ordinary::Lost(Candidate {
                book: self,
                pin: slot.pin.clone(),
            })),
            _ => slot.visible().map(Ordinary::Bound),
        });
        match found {
            Err(Error::Stale) if route == &self.route => self.enroll(who).map(Ordinary::Bound),
            other => other,
        }
    }
}

impl<'a, E, P> Candidate<'a, E, P> {
    /// Under lifecycle exclusion. Revocation and the live-token check must
    /// be one decision: Slow and stamped Idle can still park while writing.
    pub(crate) fn isolate(
        mut self,
        saved: Saved,
        end: Instant,
    ) -> Result<Recovery<'a, E, P>, Error> {
        self.pin = self.book.access(&self.pin, |slot| {
            timely(end)?;
            match slot.write {
                Write::LostSilent => (),
                Write::Fenced(prior) if prior == saved => (),
                _ => return Err(Error::Stale),
            }
            let now = Instant::now();
            if slot.waits.iter().any(|w| w.deadline > now)
                || slot.report.as_ref().is_some_and(|r| r.deadline > now)
            {
                return Err(Error::Busy);
            }
            slot.waits.clear();
            slot.report = None;
            slot.write = Write::Draining;
            // No turn advance. Only the private pointer changes. An old
            // driver cannot publish Pending or submit on the replacement.
            slot.pin.0 = Arc::new(slot.pin.identity().clone());
            Ok(slot.pin.clone())
        })?;
        Ok(Recovery(self, saved))
    }
}

impl<'a, E, P> Recovery<'a, E, P> {
    /// Outside lifecycle exclusion and all locks. Unlike retirement's
    /// journal::fence, these barriers share the hook's one original deadline.
    pub(crate) fn drain(self, end: Instant) -> Result<Drained<'a, E, P>, Error> {
        let book = self.0.book;
        for writer in &book.writers {
            timely(end)?;
            let ticket = writer.fence(&book.worktree).map_err(|err| match err {
                Rejected::Full(_) => Error::Busy,
                Rejected::Closed(_) => Error::Closed,
            })?;
            if !matches!(ticket.wait_until(end), Completion::Committed(())) {
                return Err(Error::Closed);
            }
        }
        timely(end)?;
        Ok(Drained(self))
    }
}

impl<E, P> Drained<'_, E, P> {
    /// After rechecking the durable consumer under lifecycle exclusion.
    pub(crate) fn restore(self, current: Saved, end: Instant) -> Result<Pin, Error> {
        let Recovery(candidate, saved) = &self.0;
        candidate.book.access(&candidate.pin, |slot| {
            if current != *saved || slot.write != Write::Draining {
                return Err(Error::Stale);
            }
            timely(end)?;
            slot.write = Write::Free;
            Ok(slot.pin.clone())
        })
    }
}

impl<E, P> Drop for Recovery<'_, E, P> {
    fn drop(&mut self) {
        // Lifecycle removal, even followed by a same-generation bind, wins.
        let _ = self.0.book.access(&self.0.pin, |slot| {
            if slot.write == Write::Draining {
                slot.write = Write::Fenced(self.1);
            }
            Ok(())
        });
    }
}
