//! Transfer one slot to a submitter. No lock is held between enqueues. Losing
//! the ticket leaves the slot quarantined, even after the report deadline.
use super::{Authority, Error, Pin, Reservation, timely};
use crate::writer::{Effect, Job, Priority, Ticket};
use rusqlite::Transaction;
use squeal_hooks::ReportId;
use squeal_store::StoreKind;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Write {
    Free,
    Busy,
    LostSilent,
    #[cfg(feature = "daemon-allocator")]
    Draining,
    #[cfg(feature = "daemon-allocator")]
    Fenced(super::Saved),
}

impl Write {
    pub(super) fn busy(self) -> bool {
        self != Self::Free
    }
}

pub(crate) struct Submission<'a, E, P> {
    book: &'a Authority<E, P>,
    pin: &'a Pin,
    by: Instant,
    /// Set by a Stop that does not wait for this vote.
    withdrawn: Arc<AtomicBool>,
}

impl<E, P> Authority<E, P> {
    pub(crate) fn worktree(&self) -> &str {
        &self.worktree
    }

    /// A vote counts when it comes before the report's deadline. `by` bounds
    /// only its write, which can wait for the store longer than the hook does.
    /// Where it `yields`, a Stop can end that wait.
    pub(crate) fn accepted<'a>(
        &'a self,
        pin: &'a Pin,
        id: &ReportId,
        by: Instant,
        yields: impl FnOnce(&E) -> bool,
    ) -> Result<(Submission<'a, E, P>, E), Error> {
        self.with_slot(pin, |slot| {
            timely(by)?;
            let effects = slot.accept(id)?;
            slot.report = None;
            slot.begin_write();
            let submission = Submission {
                book: self,
                pin,
                by,
                withdrawn: Arc::default(),
            };
            if yields(&effects) {
                slot.vote = Arc::downgrade(&submission.withdrawn);
            }
            Ok((submission, effects))
        })
    }

    /// For a Stop, which can be the last to tell what came after the message of
    /// that vote. A write that has not begun is withdrawn, as at its deadline,
    /// and the message is told again. One that has begun counts. Returns
    /// whether a vote was there: it can have moved the turn.
    pub(crate) fn withdraw_vote(&self, pin: &Pin) -> bool {
        // Its thread looks every 5 ms. A longer write is Busy to the caller.
        const ANSWERS: Duration = Duration::from_millis(100);
        let vote = self.access(pin, |slot| Ok(slot.vote.clone()));
        let Ok(vote) = vote else { return false };
        match vote.upgrade() {
            Some(withdrawn) => withdrawn.store(true, Ordering::Release),
            None => return false,
        }
        let end = Instant::now() + ANSWERS;
        while vote.strong_count() > 0 && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(1));
        }
        true
    }

    pub(crate) fn writing<'a>(
        &'a self,
        pin: &'a Pin,
        lease: Option<&Reservation>,
        alongside: bool,
        mut by: Instant,
    ) -> Result<Submission<'a, E, P>, Error> {
        self.with_slot(pin, |slot| {
            timely(by)?;
            if let Some(lease) = lease {
                by = by.min(slot.consume(lease)?);
            } else if !alongside
                && slot
                    .report
                    .as_ref()
                    .is_some_and(|r| r.deadline > Instant::now())
            {
                return Err(Error::Busy);
            }
            slot.begin_write();
            Ok(Submission {
                book: self,
                pin,
                by,
                withdrawn: Arc::default(),
            })
        })
    }
}

impl<E, P> Submission<'_, E, P> {
    pub(crate) fn main<T: Send + 'static>(
        &self,
        touches: impl Fn() -> Effect + Send + 'static,
        guard: impl Fn(&Transaction<'_>) -> rusqlite::Result<Option<T>> + Send + 'static,
        apply: impl Fn(&Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<Ticket<T>, Error> {
        let job = Job::guarded(self.book.worktree.clone(), Priority::Edit, guard, apply);
        self.submit(StoreKind::Main, job.declared(touches))
    }
    pub(crate) fn deadline(&self) -> Instant {
        self.by
    }
    pub(crate) fn withdrawn(&self) -> &AtomicBool {
        &self.withdrawn
    }

    /// Derive the writer and FIFO key from the same bound patch. Never take
    /// an arbitrary Job or store selector from the caller.
    pub(crate) fn side(&self, patch: crate::surfaces::Patch) -> Result<Ticket<bool>, Error> {
        let target = patch.target();
        let id = self.pin.identity();
        if target.consumer.worktree_id != self.book.worktree.as_ref()
            || target.generation != id.action
            || id.session != target.consumer.session_id.as_str()
            || id.agent != target.consumer.agent_id.as_str()
        {
            return Err(Error::Stale);
        }
        self.submit(patch.side().store(), patch.acknowledge())
    }

    fn submit<T: Send + 'static>(&self, kind: StoreKind, job: Job<T>) -> Result<Ticket<T>, Error> {
        self.book.access(self.pin, |_| {
            timely(self.by)?;
            if self.withdrawn.load(Ordering::Acquire) {
                return Err(Error::Expired);
            }
            self.book.enqueue(kind, job)
        })
    }

    /// Terminal transfer only. No submitter can enqueue a side after this.
    pub(crate) fn lost_silent(self) {
        // Revocation or retirement already owns the fence on a stale pin.
        let _ = self.book.access(self.pin, |slot| {
            slot.write = Write::LostSilent;
            Ok(())
        });
    }

    pub(crate) fn finish(self, advance: bool) -> Result<Pin, Error> {
        let fresh = advance.then(|| self.pin.next());
        self.book.access(self.pin, |slot| {
            if let Some(pin) = fresh {
                slot.pin = pin;
                slot.report = None;
                slot.waits.clear();
            }
            slot.write = Write::Free;
            Ok(slot.pin.clone())
        })
    }
}
