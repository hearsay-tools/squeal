//! One terminal offer, in one process. No endpoint, continuation or handoff.
use super::{Authority, Pin, Route};
use crate::{
    consumers, context,
    launch::{ServerGuard, Witness},
    lifecycle::Owner,
    scratch::Scratch,
    settlement::{self, Held, Settled},
    socket::{self, Refusal},
    writer::Writers,
};
use squeal_hooks::ReportId;
use squeal_store::StoreKind;
use std::{io, os::unix::fs::MetadataExt, path::Path, sync::Arc, time::Instant};

#[derive(Debug)]
pub enum PrivateError {
    Io(io::Error),
    Stale,
    Expired,
    Drain,
    Entropy,
    Settlement(settlement::Error),
    Departure(Refusal),
}
impl From<io::Error> for PrivateError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
type Result<T> = std::result::Result<T, PrivateError>;

fn timely(by: Instant) -> Result<()> {
    if Instant::now() >= by {
        Err(PrivateError::Expired)
    } else {
        Ok(())
    }
}

fn absent(scratch: &Scratch, root: &Path, by: Instant) -> Result<()> {
    timely(by)?;
    scratch.validate_root(root)?;
    match socket::ping(scratch, by) {
        Ok(_) => Err(PrivateError::Stale),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            timely(by)
        }
        Err(e) => Err(e.into()),
    }
}

fn open_writers(scratch: &Scratch, root: &Path, by: Instant) -> Result<Writers> {
    absent(scratch, root, by)?;
    if !consumers::has_store(scratch)? {
        return Err(PrivateError::Stale);
    }
    let writers = crate::writer::hook_until(by, || Writers::open(scratch))?;
    timely(by)?;
    Ok(writers)
}

/// The sole private producer. Field order joins all writers before releasing
/// lifetime also on early return, abandoned preparation or unwinding.
pub struct Private<P> {
    scratch: Scratch,
    by: Instant,
    book: Authority<Held, P>,
    owner: Owner,
    writers: Writers,
    guard: ServerGuard,
}

/// No public access to the book or any writer. Not Clone: a lost or refused
/// vote ends this operation just like a successful one.
pub struct Suspended<P> {
    scratch: Scratch,
    by: Instant,
    book: Authority<Held, P>,
    witness: Witness,
    pin: Pin,
    report: ReportId,
}

impl<P> Private<P> {
    pub fn open(scratch: &Scratch, root: &Path, by: Instant) -> Result<Self> {
        let guard = Self::acquire(scratch, root, by)?;
        Self::from_guard(scratch, root, by, guard)
    }

    pub(crate) fn acquire(scratch: &Scratch, root: &Path, by: Instant) -> Result<ServerGuard> {
        absent(scratch, root, by)?;
        Ok(ServerGuard::acquire(scratch)?)
    }

    /// Continue under a resumed preflight witness. Never substitute a fresh
    /// acquisition after an intervening owner, even on the same clone.
    pub(crate) fn from_guard(
        scratch: &Scratch,
        root: &Path,
        by: Instant,
        guard: ServerGuard,
    ) -> Result<Self> {
        let named = scratch.lifetime_lock()?.symlink_metadata()?;
        let held = guard.lifetime_file().metadata()?;
        if (held.dev(), held.ino()) != (named.dev(), named.ino()) {
            return Err(PrivateError::Stale);
        }
        guard.lifetime_file().try_lock().map_err(io::Error::from)?;
        let writers = open_writers(scratch, root, by)?;
        let route = Route {
            server: guard.incarnation().to_owned(),
            root: root.to_str().ok_or(PrivateError::Stale)?.to_owned(),
            registration: format!(
                "{:032x}",
                super::entropy().map_err(|_| PrivateError::Entropy)?
            ),
        };
        Ok(Self {
            scratch: scratch.clone(),
            by,
            book: Authority::new(route, &writers),
            owner: Owner::new(scratch, &writers, context::forget),
            writers,
            guard,
        })
    }
    pub(crate) fn commit_legacy(
        &self,
        history: crate::hook_presence::History<'_>,
        change: crate::hook_presence::LegacyChange,
    ) -> io::Result<bool> {
        history.commit_legacy(change, &self.writers.writer(StoreKind::Main))
    }
    pub(crate) fn scope(&self) -> (&Scratch, Instant) {
        (&self.scratch, self.by)
    }
    pub fn guard(&self) -> &ServerGuard {
        &self.guard
    }
    pub fn owner(&self) -> &Owner {
        &self.owner
    }
    pub fn book(&self) -> &Authority<Held, P> {
        &self.book
    }
    pub fn route(&self) -> &Route {
        &self.book.route
    }

    /// Standalone immediate operations have no vote. Join before returning.
    pub fn close(self) -> Result<()> {
        self.writers.close()?;
        healthy(&self.owner, &self.book)
    }

    /// Exclusive ownership excludes every producer. Close drains all three
    /// queues, including tickets abandoned by the caller. A failed drain
    /// must never produce a resumable offer.
    pub fn suspend(mut self, pin: Pin, report: ReportId) -> Result<Suspended<P>> {
        self.writers.close()?;
        healthy(&self.owner, &self.book)?;
        let Some([slot]) = self.book.slots.get_mut().unwrap().as_deref() else {
            return Err(PrivateError::Stale);
        };
        let held = slot
            .report
            .as_ref()
            .filter(|r| r.held(&report))
            .ok_or(PrivateError::Stale)?;
        if slot.write.busy() || !slot.waits.is_empty() || !Arc::ptr_eq(&slot.pin.0, &pin.0) {
            return Err(PrivateError::Stale);
        }
        let by = self.by.min(held.deadline);
        absent(&self.scratch, Path::new(&self.book.route.root), by)?;
        let witness = self.guard.suspend(&self.scratch)?;
        timely(by)?;
        Ok(Suspended {
            scratch: self.scratch,
            by,
            book: self.book,
            witness,
            pin,
            report,
        })
    }
}

impl<P> Suspended<P> {
    /// Call on the same private pair only. A successful child decision must
    /// finish guarded departure here, never by reacquiring after return.
    /// Use the advanced pin and the accepted mark with `end_marked_child`.
    /// A legacy unmarked bundle cannot authorize private removal.
    pub fn verdict(
        self,
        report: &ReportId,
        accepted: bool,
        at: i64,
        by: Instant,
        depart: impl FnOnce(
            &Owner,
            &Authority<Held, P>,
            (&Pin, consumers::LeaveStamp),
            Instant,
        ) -> std::result::Result<(), Refusal>,
    ) -> Result<Option<Settled>> {
        let by = self.by.min(by);
        timely(by)?;
        if *report != self.report {
            return Err(PrivateError::Stale);
        }
        let _guard = self.witness.resume()?;
        let mut book = self.book;
        let root = Path::new(&book.route.root);
        if !accepted {
            absent(&self.scratch, root, by)?;
            return book
                .verdict(&self.pin, &self.report, false, at, by)
                .map_err(PrivateError::Settlement);
        }
        let writers = open_writers(&self.scratch, root, by)?;
        book.writers = StoreKind::ALL.map(|kind| writers.writer(kind));
        let result = book
            .verdict(&self.pin, &self.report, true, at, by)
            .map_err(PrivateError::Settlement)
            .and_then(|result| {
                if let Some(settled) = &result
                    && settled.end_child
                {
                    timely(by)?;
                    let stamp = settled.leave.ok_or(PrivateError::Stale)?;
                    let owner = Owner::new(&self.scratch, &writers, context::forget);
                    depart(&owner, &book, (&settled.pin, stamp), by)
                        .map_err(PrivateError::Departure)?;
                }
                Ok(result)
            });
        writers.close()?;
        result
    }
}

fn healthy<P>(owner: &Owner, book: &Authority<Held, P>) -> Result<()> {
    if owner.closed()
        || book.writers.iter().any(|w| {
            let s = w.stats();
            !s.closed
                || s.active
                || s.depth != 0
                || s.ambiguous != 0
                || s.failures != 0
                || s.maintenance_errors != 0
        })
    {
        return Err(PrivateError::Drain);
    }
    Ok(())
}

impl<P> Authority<Held, P> {
    pub(crate) fn matches_private(&self, route: &Route) -> bool {
        self.route == *route
    }
}
