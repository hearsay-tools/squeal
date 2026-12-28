use super::{Authority, Error, Pin, Slot, Write, bounded, index, timely, token};
use crate::writer::{Job, Priority, Ticket};
use rusqlite::Transaction;
use squeal_hooks::ReportId;
use squeal_store::StoreKind;
use std::time::Instant;

/// Not a wire token. Held by the preparer or, after a positive vote, the
/// submitter. The gate checks it anew on each writer submission.
pub struct Reservation {
    pub(super) pin: Pin,
    id: ReportId,
}

impl Reservation {
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn id(&self) -> &ReportId {
        &self.id
    }

    pub(crate) fn pin(&self) -> &Pin {
        &self.pin
    }
}

pub(super) struct Report<E> {
    id: ReportId,
    pub(super) deadline: Instant,
    phase: Phase<E>,
}

enum Phase<E> {
    Preparing,
    Held(E),
    Accepted { submitted: [bool; 3] },
}

impl<E, P> Authority<E, P> {
    pub fn reserve(&self, pin: &Pin, deadline: Instant) -> Result<Reservation, Error> {
        let id = ReportId(token('r')?);
        let deadline = bounded(deadline);
        self.with_slot(pin, |slot| slot.reserve(id, deadline))
    }

    /// Publish the token only after capturing the exact shown effect and prior marks.
    pub fn prepare(&self, lease: Reservation, effects: E) -> Result<ReportId, Error> {
        self.with_slot(&lease.pin, |slot| {
            let report = current(&mut slot.report, &lease.id)?;
            if !matches!(report.phase, Phase::Preparing) {
                return Err(Error::Stale);
            }
            report.phase = Phase::Held(effects);
            slot.offered = true;
            Ok(lease.id)
        })
    }

    /// Whether a hook may have shown a report of this enrollment. A slot that
    /// another daemon left behind counts as never offered.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn offered(&self, pin: &Pin) -> Result<bool, Error> {
        self.access(pin, |slot| Ok(slot.offered))
    }

    /// Whether a hook still owes the vote on a report that it may have printed,
    /// or one of them is being written.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn owed(&self) -> bool {
        let now = Instant::now();
        let slots = self.slots.lock().unwrap();
        slots.iter().flatten().any(|slot| {
            let held = |r: &Report<E>| r.deadline > now && matches!(r.phase, Phase::Held(_));
            slot.write == Write::Busy || slot.report.as_ref().is_some_and(held)
        })
    }

    /// A parked continuation also pins the engine, between polls.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn waiting(&self) -> bool {
        let now = Instant::now();
        self.slots
            .lock()
            .unwrap()
            .iter()
            .flatten()
            .any(|slot| slot.write.busy() || slot.waits.iter().any(|w| w.deadline > now))
    }

    /// The report that this pin owes a vote on.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn held(&self, pin: &Pin) -> Option<ReportId> {
        let held = |r: &Report<E>| matches!(r.phase, Phase::Held(_)).then(|| r.id.clone());
        self.access(pin, |slot| Ok(slot.report.as_ref().and_then(held)))
            .ok()?
    }

    /// A step that is refused after its offer never sends it, so no vote comes.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn withdraw_offer(&self, pin: &Pin, before: Option<&ReportId>) {
        let _ = self.access(pin, |slot| {
            let sent = |r: &Report<E>| Some(&r.id) == before || !matches!(r.phase, Phase::Held(_));
            if !slot.report.as_ref().is_none_or(sent) {
                slot.report = None;
            }
            Ok(())
        });
    }

    /// Negative consumes the token without returning effects. Ordinary EOF doesn't vote.
    pub fn vote(
        &self,
        pin: &Pin,
        id: &ReportId,
        accepted: bool,
    ) -> Result<Option<(Reservation, E)>, Error> {
        self.with_slot(pin, |slot| {
            let effects = slot.accept(id)?;
            if !accepted {
                slot.report = None;
                return Ok(None);
            }
            Ok(Some((
                Reservation {
                    pin: pin.clone(),
                    id: id.clone(),
                },
                effects,
            )))
        })
    }

    /// One batch per store. A standalone silent effect can submit directly
    /// from Preparing. Never resubmit a returned ticket or a rolled-back job.
    pub fn submit<T: Send + 'static>(
        &self,
        lease: &Reservation,
        kind: StoreKind,
        apply: impl Fn(&Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<Ticket<T>, Error> {
        let job = Job::new(self.worktree.clone(), Priority::Edit, apply);
        self.with_slot(&lease.pin, |slot| {
            let report = current(&mut slot.report, &lease.id)?;
            if matches!(report.phase, Phase::Preparing) {
                report.phase = Phase::Accepted {
                    submitted: [false; 3],
                };
            }
            let Phase::Accepted { submitted } = &mut report.phase else {
                return Err(Error::Stale);
            };
            let sent = &mut submitted[index(kind)];
            if *sent {
                return Err(Error::Stale);
            }
            let ticket = self.enqueue(kind, job)?;
            *sent = true;
            Ok(ticket)
        })
    }

    /// Drop cleanup after an alongside writer won admission. This cannot
    /// vote, release the writer, or release a held or successor report.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn abandon_preparing(&self, pin: &Pin, id: &ReportId) {
        // A revoked pin has already lost its reservation.
        let _ = self.access(pin, |slot| {
            if slot
                .report
                .as_ref()
                .is_some_and(|r| r.id == *id && matches!(r.phase, Phase::Preparing))
            {
                slot.report = None;
            }
            Ok(())
        });
    }

    /// Abort preparation or release after settlement. Never release a successor.
    pub fn release(&self, lease: Reservation) -> Result<(), Error> {
        self.with_slot(&lease.pin, |slot| {
            current(&mut slot.report, &lease.id)?;
            slot.report = None;
            Ok(())
        })
    }
}

fn current<'a, E>(
    slot: &'a mut Option<Report<E>>,
    id: &ReportId,
) -> Result<&'a mut Report<E>, Error> {
    let report = slot.as_mut().filter(|r| r.id == *id).ok_or(Error::Stale)?;
    timely(report.deadline)?;
    Ok(report)
}

impl<E, P> Slot<E, P> {
    pub(super) fn consume(&mut self, lease: &Reservation) -> Result<Instant, Error> {
        let report = current(&mut self.report, &lease.id)?;
        if !matches!(report.phase, Phase::Preparing) {
            return Err(Error::Stale);
        }
        let by = report.deadline;
        self.report = None;
        Ok(by)
    }

    pub(super) fn accept(&mut self, id: &ReportId) -> Result<E, Error> {
        let report = current(&mut self.report, id)?;
        if !matches!(report.phase, Phase::Held(_)) {
            return Err(Error::Stale);
        }
        let Phase::Held(effects) = std::mem::replace(
            &mut report.phase,
            Phase::Accepted {
                submitted: [false; 3],
            },
        ) else {
            unreachable!()
        };
        Ok(effects)
    }

    pub(super) fn reserve(
        &mut self,
        id: ReportId,
        deadline: Instant,
    ) -> Result<Reservation, Error> {
        timely(deadline)?;
        if self
            .report
            .as_ref()
            .is_some_and(|r| r.deadline > Instant::now())
        {
            return Err(Error::Busy);
        }
        self.report = Some(Report {
            id: id.clone(),
            deadline,
            phase: Phase::Preparing,
        });
        Ok(Reservation {
            pin: self.pin.clone(),
            id,
        })
    }
}

#[cfg(feature = "daemon-allocator")]
impl<E> Report<E> {
    pub(super) fn held(&self, id: &ReportId) -> bool {
        self.id == *id && matches!(self.phase, Phase::Held(_))
    }
}
