//! One short submission gate per engine registration. Never hand a raw writer to
//! a hook. See NOTES.md for lifecycle ordering and the limits of this fence.
#[cfg(feature = "daemon-allocator")]
mod private;
#[cfg(feature = "daemon-allocator")]
pub use private::{Private, PrivateError, Suspended};

#[cfg(feature = "daemon-allocator")]
mod recovery;
#[cfg(feature = "daemon-allocator")]
pub(crate) use recovery::{Ordinary, Saved};
#[cfg(feature = "daemon-allocator")]
mod notes;
mod reports;
mod submission;
mod waits;

pub(crate) use submission::Submission;
use submission::Write;

pub use reports::Reservation;
pub use waits::{Poll, WaitKind};

use crate::journal;
use crate::writer::{Job, Priority, Rejected, Ticket, Writer, Writers};
use rusqlite::Transaction;
use squeal_hooks::{Generation, Hook, MAX_WAIT_MS};
use squeal_store::{StoreKind, layout};
use std::io;
use std::sync::{Arc, Mutex, Weak, atomic::AtomicBool};
use std::time::{Duration, Instant};

pub const MAX_CONSUMERS: usize = 256;

#[derive(Clone, PartialEq, Eq)]
pub struct Route {
    pub server: String,
    pub root: String,
    pub registration: String,
}

/// Pointer identity is the local turn incarnation. Never reconstruct it from
/// a timestamp, or re-resolve a pin to finish an operation after a wait.
#[derive(Clone)]
pub struct Pin(Arc<Hook<Generation>>, u64);

impl Pin {
    /// For stop::View only within this enrollment. The Pin itself is the fence.
    pub fn turn(&self) -> u64 {
        self.1
    }
    pub(crate) fn identity(&self) -> &Hook<Generation> {
        &self.0
    }
    fn next(&self) -> Self {
        Self(Arc::new((*self.0).clone()), self.1 + 1)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Stale,
    Busy,
    Expired,
    Closed,
    Entropy,
}

struct Slot<E, P> {
    pin: Pin,
    write: Write,
    report: Option<reports::Report<E>>,
    waits: Vec<waits::Wait<P>>,
    /// A report of this enrollment was handed out, in any turn.
    offered: bool,
    /// The accepted vote that a Stop may withdraw, while it is being written.
    vote: Weak<AtomicBool>,
    /// The last contact that its hook did not wait for (032-624).
    contact: Option<Ticket<bool>>,
    #[cfg(feature = "daemon-allocator")]
    writing: Option<i64>,
    #[cfg(feature = "daemon-allocator")]
    written: Option<(i64, i64)>,
    #[cfg(feature = "daemon-allocator")]
    stop: Arc<Mutex<()>>,
}

impl<E, P> Slot<E, P> {
    fn visible(&self) -> Result<Pin, Error> {
        #[cfg(feature = "daemon-allocator")]
        if matches!(self.write, Write::Draining | Write::Fenced(_)) {
            return Err(Error::Busy);
        }
        Ok(self.pin.clone())
    }

    fn new(consumer: Hook<Generation>) -> Self {
        Self {
            pin: Pin(Arc::new(consumer), 0),
            write: Write::Free,
            report: None,
            waits: vec![],
            offered: false,
            vote: Weak::new(),
            contact: None,
            #[cfg(feature = "daemon-allocator")]
            writing: None,
            #[cfg(feature = "daemon-allocator")]
            written: None,
            #[cfg(feature = "daemon-allocator")]
            stop: Default::default(),
        }
    }
}

/// E is the exact held effect bundle. P is the state between short polls.
pub struct Authority<E, P> {
    route: Route,
    slots: Mutex<Option<Vec<Slot<E, P>>>>,
    // Barriers behind the writes of revoked slots, by writer, not yet reached.
    undrained: Mutex<Vec<(usize, Option<Ticket<()>>)>>,
    worktree: Arc<str>,
    writers: [Writer; 3],
}

impl<E, P> Authority<E, P> {
    /// Trusted service facts only. Root is the canonical, validated UTF-8 path.
    pub fn new(route: Route, writers: &Writers) -> Self {
        Self::from_handles(route, StoreKind::ALL.map(|kind| writers.writer(kind)))
    }

    pub(crate) fn from_handles(route: Route, writers: [Writer; 3]) -> Self {
        Self {
            worktree: layout::worktree_id_of_real_path(&route.root).into(),
            route,
            slots: Mutex::new(Some(Vec::new())),
            undrained: Mutex::default(),
            writers,
        }
    }

    /// Lifecycle owner only, after reading the authoritative durable generation.
    /// A request cannot evict an existing consumer, even across harnesses.
    pub fn enroll(&self, consumer: Hook<Generation>) -> Result<Pin, Error> {
        if !self.drained() {
            return Err(Error::Busy);
        }
        let mut guard = self.slots.lock().unwrap();
        let slots = guard.as_mut().ok_or(Error::Stale)?;
        if slots.len() == MAX_CONSUMERS
            || slots.iter().any(|slot| {
                let known = &slot.pin.0;
                known.session == consumer.session && known.agent == consumer.agent
            })
        {
            return Err(Error::Busy);
        }
        let slot = Slot::new(consumer);
        let pin = slot.pin.clone();
        slots.push(slot);
        Ok(pin)
    }

    pub fn resolve(&self, route: &Route, consumer: &Hook<Generation>) -> Result<Pin, Error> {
        self.lookup(route, consumer, Slot::visible)
    }

    fn lookup<T>(
        &self,
        route: &Route,
        consumer: &Hook<Generation>,
        read: impl FnOnce(&Slot<E, P>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        if route != &self.route {
            return Err(Error::Stale);
        }
        let guard = self.slots.lock().unwrap();
        let slots = guard.as_ref().ok_or(Error::Stale)?;
        let slot = slots
            .iter()
            .find(|s| s.pin.identity() == consumer)
            .ok_or(Error::Stale)?;
        read(slot)
    }

    fn with_slot<T>(
        &self,
        pin: &Pin,
        f: impl FnOnce(&mut Slot<E, P>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.access(pin, |slot| {
            if slot.write.busy() {
                return Err(Error::Busy);
            }
            f(slot)
        })
    }

    fn access<T>(
        &self,
        pin: &Pin,
        f: impl FnOnce(&mut Slot<E, P>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut guard = self.slots.lock().unwrap();
        let slot = guard
            .as_mut()
            .ok_or(Error::Stale)?
            .iter_mut()
            .find(|s| Arc::ptr_eq(&s.pin.0, &pin.0))
            .ok_or(Error::Stale)?;
        f(slot)
    }

    /// Invalidate outstanding operations on a superseding prompt, even if the
    /// same generation is idle again by the time an old poll finishes.
    pub fn advance(&self, pin: &Pin) -> Result<Pin, Error> {
        let fresh = Slot {
            pin: pin.next(),
            write: Write::Free,
            report: None,
            waits: vec![],
            offered: false,
            vote: Weak::new(),
            contact: None,
            #[cfg(feature = "daemon-allocator")]
            writing: None,
            #[cfg(feature = "daemon-allocator")]
            written: None,
            #[cfg(feature = "daemon-allocator")]
            stop: Default::default(),
        };
        let next = fresh.pin.clone();
        let _old = self.with_slot(pin, |slot| {
            let offered = slot.offered;
            #[cfg(feature = "daemon-allocator")]
            let fresh = Slot {
                writing: slot.writing,
                written: slot.written,
                ..fresh
            };
            Ok(std::mem::replace(slot, Slot { offered, ..fresh }))
        })?;
        Ok(next)
    }

    /// Invalidate before ending or replacing this generation. Fence before reseeding.
    pub fn revoke(&self, pin: &Pin) -> Result<(), Error> {
        let mut guard = self.slots.lock().unwrap();
        let slots = guard.as_mut().ok_or(Error::Stale)?;
        let index = slots
            .iter()
            .position(|s| Arc::ptr_eq(&s.pin.0, &pin.0))
            .ok_or(Error::Stale)?;
        let old = slots.swap_remove(index);
        drop(guard);
        drop(old);
        Ok(())
    }

    /// Lifecycle-only. Compare and revoke the invoking turn in the same decision.
    /// A concurrent submission can still rotate a turn, so decline guarded
    /// retirement until it settles. Unguarded departure drains it instead.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn revoke_matching(
        &self,
        session: &str,
        agent: Option<&str>,
        expected: Option<&Pin>,
    ) -> Result<bool, Error> {
        let mut guard = self.slots.lock().unwrap();
        let slots = guard.as_mut().ok_or(Error::Stale)?;
        let matches =
            |s: &Slot<E, P>| s.pin.0.session == session && agent.is_none_or(|a| s.pin.0.agent == a);
        if let Some(pin) = expected {
            let slot = slots
                .iter()
                .find(|s| matches(s) && Arc::ptr_eq(&s.pin.0, &pin.0))
                .ok_or(Error::Stale)?;
            if slot.write.busy() {
                return Err(Error::Busy);
            }
        }
        let before = slots.len();
        slots.retain(|s| !matches(s));
        Ok(slots.len() != before)
    }

    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn current(&self, pin: &Pin) -> Result<(), Error> {
        self.access(pin, |_| Ok(()))
    }

    /// Take the live Stop pair's turn outside the receipt lock.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn stop_step(&self, pin: &Pin) -> Result<Arc<Mutex<()>>, Error> {
        self.access(pin, |slot| Ok(slot.stop.clone()))
    }

    /// After comparing durable evidence, reject a rotated pin or a writer
    /// that has not yet published its resulting pin. Not a reservation.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn quiescent(&self, pin: &Pin) -> Result<(), Error> {
        self.with_slot(pin, |_| Ok(()))
    }

    /// Close admission synchronously, before releasing the registry lock.
    pub fn retire(&self) {
        let _old = self.slots.lock().unwrap().take();
    }

    /// Blocking, outside every registry lock. Failure forbids replacement.
    pub fn fence(&self) -> io::Result<()> {
        if self.slots.lock().unwrap().is_some() {
            return Err(io::Error::other("receipt producers still active"));
        }
        self.drain()
    }

    /// Also used after revoke, under lifecycle exclusion for the affected slot.
    pub fn drain(&self) -> io::Result<()> {
        for writer in &self.writers {
            journal::fence(writer, &self.worktree)?;
        }
        Ok(())
    }

    /// `drain` for a hook: gives up at its deadline and keeps the barriers.
    /// Until they are reached this worktree admits no slot, so no lookup can
    /// restore one ahead of its old side writes. Other worktrees go on.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn drain_until(&self, end: Instant) -> Result<(), Error> {
        let barriers = (0..self.writers.len()).map(|i| (i, None));
        self.undrained.lock().unwrap().extend(barriers);
        while !self.drained() {
            timely(end)?;
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        Ok(())
    }

    fn drained(&self) -> bool {
        let mut left = self.undrained.lock().unwrap();
        left.retain_mut(|(writer, ticket)| match ticket {
            Some(t) => !matches!(t.poll(), Some(crate::writer::Completion::Committed(()))),
            None => {
                *ticket = self.writers[*writer].fence(&self.worktree).ok();
                true
            }
        });
        left.is_empty()
    }

    /// Immediate turn/Stop records. Not for held news. A competing preparation
    /// must not block synchronization between the fast and waiting entries.
    pub fn synchronize<T: Send + 'static>(
        &self,
        pin: &Pin,
        deadline: Instant,
        apply: impl Fn(&Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<Ticket<T>, Error> {
        let job = Job::new(self.worktree.clone(), Priority::Edit, apply);
        self.with_slot(pin, |_| {
            timely(deadline)?;
            self.enqueue(StoreKind::Main, job)
        })
    }

    /// A record of the consumer that no turn owns: calls of one agent that run
    /// at once all store theirs, whichever of them takes up the turn (032-900).
    /// `apply` checks the generation. A drain waits for it as for the others.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn beside<T: Send + 'static>(
        &self,
        by: Instant,
        apply: impl Fn(&Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<T, Error> {
        timely(by)?;
        let job = Job::new(self.worktree.clone(), Priority::Edit, apply);
        match self.enqueue(StoreKind::Main, job)?.settle(by) {
            Some(crate::writer::Completion::Committed(value)) => Ok(value),
            None => Err(Error::Busy),
            Some(_) => Err(Error::Stale),
        }
    }

    /// Ends a silent contact, optionally caching a proof that consumes no news.
    /// Nobody waits for it and the slot stays free. The store can
    /// be held for longer than the time between two hooks: one such write is
    /// enough then. A full queue drops it, as the end of the daemon does.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn leave_contact(&self, lease: Reservation, job: Job<bool>) -> Result<(), Error> {
        self.with_slot(&lease.pin, |slot| {
            slot.consume(&lease)?;
            if slot.contact.as_mut().is_some_and(|t| t.poll().is_none()) {
                return Ok(());
            }
            slot.contact = match self.enqueue(StoreKind::Main, job) {
                Ok(ticket) => Some(ticket),
                Err(Error::Busy) => None,
                Err(e) => return Err(e),
            };
            Ok(())
        })
    }

    fn enqueue<T: Send + 'static>(&self, kind: StoreKind, job: Job<T>) -> Result<Ticket<T>, Error> {
        self.writers[index(kind)].submit(job).map_err(|e| match e {
            Rejected::Full(_) => Error::Busy,
            Rejected::Closed(_) => Error::Closed,
        })
    }
}

fn index(kind: StoreKind) -> usize {
    StoreKind::ALL.iter().position(|k| *k == kind).unwrap()
}

fn timely(end: Instant) -> Result<(), Error> {
    if Instant::now() >= end {
        Err(Error::Expired)
    } else {
        Ok(())
    }
}

fn bounded(end: Instant) -> Instant {
    end.min(Instant::now() + Duration::from_millis(MAX_WAIT_MS.into()))
}

// Always mint outside the gate. The wire token alone never proves identity.
pub(crate) fn token(prefix: char) -> Result<String, Error> {
    Ok(format!("{prefix}{:032x}", entropy()?))
}

fn entropy() -> Result<u128, Error> {
    crate::primitives::random_bytes()
        .map(u128::from_be_bytes)
        .map_err(|_| Error::Entropy)
}
