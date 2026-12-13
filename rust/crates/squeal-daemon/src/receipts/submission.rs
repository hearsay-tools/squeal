//! Transfer one slot to a submitter. No lock is held between enqueues. Losing
//! the ticket leaves the slot quarantined, even after the report deadline.
use super::{Authority, Error, Pin, Reservation, reports::current, timely};
use crate::writer::{Job, Priority, Ticket};
use rusqlite::Transaction;
use squeal_hooks::ReportId;
use squeal_store::StoreKind;
use std::time::Instant;

pub(crate) struct Submission<'a, E, P> {
    book: &'a Authority<E, P>,
    pin: &'a Pin,
    by: Instant,
}

impl<E, P> Authority<E, P> {
    pub(crate) fn worktree(&self) -> &str {
        &self.worktree
    }

    pub(crate) fn accepted<'a>(
        &'a self,
        pin: &'a Pin,
        id: &ReportId,
        by: Instant,
    ) -> Result<(Submission<'a, E, P>, E), Error> {
        self.with_slot(pin, |slot| {
            timely(by)?;
            let effects = slot.accept(id)?;
            let report = slot.report.take().unwrap();
            slot.writing = true;
            Ok((
                Submission {
                    book: self,
                    pin,
                    by: by.min(report.deadline),
                },
                effects,
            ))
        })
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
                by = by.min(current(&mut slot.report, &lease.id)?.deadline);
                slot.report = None;
            } else if !alongside
                && slot
                    .report
                    .as_ref()
                    .is_some_and(|r| r.deadline > Instant::now())
            {
                return Err(Error::Busy);
            }
            slot.writing = true;
            Ok(Submission {
                book: self,
                pin,
                by,
            })
        })
    }
}

impl<E, P> Submission<'_, E, P> {
    pub(crate) fn main<T: Send + 'static>(
        &self,
        apply: impl Fn(&Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<Ticket<T>, Error> {
        self.submit(
            StoreKind::Main,
            Job::new(self.book.worktree.clone(), Priority::Edit, apply),
        )
    }
    pub(crate) fn deadline(&self) -> Instant {
        self.by
    }

    // Only the settlement driver can enqueue a prebuilt side patch. It has
    // verified the consumer (and thus the job's FIFO key) before admission.
    pub(crate) fn submit<T: Send + 'static>(
        &self,
        kind: StoreKind,
        job: Job<T>,
    ) -> Result<Ticket<T>, Error> {
        self.book.access(self.pin, |_| {
            timely(self.by)?;
            self.book.enqueue(kind, job)
        })
    }
    pub(crate) fn finish(self, advance: bool) -> Result<Pin, Error> {
        let fresh = advance.then(|| self.pin.next());
        self.book.access(self.pin, |slot| {
            if let Some(pin) = fresh {
                slot.pin = pin;
                slot.report = None;
                slot.waits.clear();
            }
            slot.writing = false;
            Ok(slot.pin.clone())
        })
    }
}
