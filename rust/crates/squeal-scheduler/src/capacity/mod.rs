//! Clone-local admission for independent engine loops.
//! See `NOTES.md` for the step, ack and teardown contract.

mod analysis;
mod handoff;
pub mod host;
use super::{Allocation, Ask, Grant, Kind, Tier};
pub use analysis::AnalysisPermit;
pub use handoff::{Back, Entitlement, Handoff, Permit};
use std::collections::{BTreeMap, VecDeque};
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};

const RETRY_MS: u64 = 25;
const WAIT_INTEREST_MS: u64 = 250;

/// One clone. Cloning the handle shares the same budget and waiter order.
#[derive(Clone)]
pub struct Capacity {
    limit: usize,
    registrations: usize,
    state: Arc<Mutex<State>>,
}

/// Local plus reserved never exceeds the limit. Unleased can exceed it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub local: usize,
    pub reserved: usize,
    pub unleased: usize,
}

#[derive(Default)]
struct State {
    analysis: Usage,
    sequence: u64,
    /// The latest engine `now` any turn reported. Returns poll without a
    /// clock of their own; their interest ages on this one origin.
    clock: u64,
    transfers: BTreeMap<u64, handoff::Transfer>,
    slots: BTreeMap<u64, Usage>,
    beside: BTreeMap<u64, (super::RunId, usize)>,
    waiting: VecDeque<Waiter>,
}

struct Waiter {
    owner: u64,
    /// 0 for the planner's offers, else the returning dispatch's generation.
    flight: u64,
    urgent: bool,
    expires: u64,
}

impl State {
    fn usage(&self) -> Usage {
        let mut total = self.analysis;
        for slot in self.slots.values() {
            total.local += slot.local;
            total.reserved += slot.reserved;
            total.unleased = total.unleased.saturating_add(slot.unleased);
        }
        for (_, width) in self.beside.values() {
            total.unleased = total.unleased.saturating_add(*width);
        }
        total
    }

    fn free(&self, limit: usize) -> usize {
        let used = self.usage();
        (limit - used.local - used.reserved).saturating_sub(used.unleased)
    }

    /// The planner's interest only. A return's wait outlives engine turns.
    fn withdraw(&mut self, owner: u64) {
        self.waiting.retain(|w| w.owner != owner || w.flight != 0);
    }

    fn observe(&mut self, now: u64) {
        self.clock = self.clock.max(now);
    }

    // FIFO within each priority. Don't let a stream of small asks starve a
    // wider head. A waiter stalled outside the scheduler loses only its place.
    // A registration has at most two entries: its planner and one return.
    fn first(&mut self, owner: u64, flight: u64, urgent: bool, now: u64) -> bool {
        let me = |w: &Waiter| w.owner == owner && w.flight == flight;
        self.waiting
            .retain(|w| w.expires > now && (!me(w) || w.urgent == urgent));
        let expires = now.saturating_add(WAIT_INTEREST_MS);
        if let Some(w) = self.waiting.iter_mut().find(|w| me(w)) {
            w.expires = expires;
        } else {
            self.waiting.push_back(Waiter {
                owner,
                flight,
                urgent,
                expires,
            });
        }
        self.waiting
            .iter()
            .find(|w| w.urgent)
            .or_else(|| self.waiting.front())
            .is_some_and(me)
    }
}

impl Capacity {
    pub fn new(limit: NonZeroUsize, registrations: NonZeroUsize) -> Self {
        Self {
            limit: limit.get(),
            registrations: registrations.get(),
            state: Arc::default(),
        }
    }

    /// One non-cloneable handle per incarnation. Refuse when full or out of ids.
    pub fn register(&self) -> Option<Admission> {
        let mut state = self.state.lock().unwrap();
        if state.slots.len() >= self.registrations {
            return None;
        }
        let owner = state.sequence.checked_add(1)?;
        state.sequence = owner;
        state.slots.insert(owner, Usage::default());
        Some(Admission {
            pool: self.clone(),
            owner,
        })
    }

    pub fn usage(&self) -> Usage {
        self.state.lock().unwrap().usage()
    }
}

/// Retain through engine shutdown. Drop retires only this incarnation.
pub struct Admission {
    pool: Capacity,
    owner: u64,
}

impl Drop for Admission {
    fn drop(&mut self) {
        let mut state = self.pool.state.lock().unwrap();
        state.waiting.retain(|w| w.owner != self.owner);
        state.slots.remove(&self.owner);
        state.beside.remove(&self.owner);
        state.transfers.remove(&self.owner);
    }
}

impl Admission {
    /// `now` is absolute monotonic ms, shared across the clone.
    pub fn turn(&mut self, now: u64) -> Turn<'_> {
        Turn {
            admission: self,
            now,
            offered: false,
            denied: false,
            unsatisfiable: None,
            finished: false,
        }
    }
}

/// At most one engine step. The guard owns no lock, even during launch.
#[must_use = "finish with the engine's active tier after every step"]
pub struct Turn<'a> {
    admission: &'a mut Admission,
    now: u64,
    offered: bool,
    denied: bool,
    unsatisfiable: Option<Ask>,
    finished: bool,
}

#[derive(Debug)]
pub struct Decision {
    /// Min with the engine wake. None means no extra capacity wake.
    pub retry_at: Option<u64>,
    /// First impossible minimum or malformed ask, even if another lane ran.
    pub unsatisfiable: Option<Ask>,
}

impl Turn<'_> {
    /// Pass as the synchronous `step_with` callback. Alternatives in one
    /// decision share one reservation, the largest grant so far, not their sum.
    pub fn offer(&mut self, ask: Ask) -> Option<Grant> {
        self.offered = true;
        let Admission { pool, owner } = &*self.admission;
        // The backlog floor applies to a multi-file tier. When even an
        // empty pool cannot fit it, reserve for a single file instead.
        let (least, want) =
            if matches!(ask.kind, Kind::Backlog | Kind::Turn) && ask.least > pool.limit {
                (1, 1)
            } else {
                (ask.least, ask.want)
            };
        if ask.least == 0 || ask.least > ask.want || least > pool.limit {
            self.unsatisfiable.get_or_insert(ask);
            return None;
        }
        let mut state = pool.state.lock().unwrap();
        state.observe(self.now);
        let slot = state.slots[owner];
        if slot.local != 0 || slot.unleased != 0 {
            return None; // A previous flight still owns this engine.
        }
        let urgent = matches!(ask.kind, Kind::Edit | Kind::Batch);
        let mut available = slot.reserved;
        if available < want && state.first(*owner, 0, urgent, self.now) {
            available += state.free(pool.limit);
        }
        if available < least {
            self.denied = true;
            return None;
        }
        let workers = available.min(want);
        state.slots.get_mut(owner).unwrap().reserved = slot.reserved.max(workers);
        state.withdraw(*owner);
        Some(Grant {
            workers,
            full_width: Some(pool.limit),
        })
    }

    /// Reconcile against `active_tier()` after a step (including no launch),
    /// and on a fresh turn after successful ack. Never infer release from
    /// cancellation, execution status, a writer submission or a timer.
    /// A planned turn without an ask has no demand: it withdraws.
    pub fn finish(self, active: Option<&Tier>) -> Decision {
        self.settle(active, false)
    }

    /// As `finish`, for a step that returned before planning (a timer-only
    /// reconcile, a pending write) or an observation after ack. Demand is
    /// unknown, so a waiter without an offer keeps its place unrenewed: its
    /// next offer renews it, expiry or a planned turn ends it.
    pub fn interrupted(self, active: Option<&Tier>) -> Decision {
        self.settle(active, true)
    }

    fn settle(mut self, active: Option<&Tier>, unplanned: bool) -> Decision {
        let mut actual = Usage::default();
        if let Some(tier) = active {
            match tier.allocation {
                Allocation::Local(n) => actual.local = n,
                Allocation::Unleased => actual.unleased = tier.files.len(),
                Allocation::Remote(_) => (),
            }
        }
        let Admission { pool, owner } = &*self.admission;
        let mut state = pool.state.lock().unwrap();
        state.observe(self.now);
        // A surviving local beside tier remains in its own unleased charge
        // through ack. It is not a second charge or a primary-slot owner.
        let active = active.filter(|tier| {
            !state
                .beside
                .get(owner)
                .is_some_and(|(id, _)| *id == tier.id)
        });
        if active.is_none() {
            actual = Usage::default();
            state.retire_flight(*owner);
        } else if state.transfers.get(owner).is_some_and(|t| t.changed) {
            actual = state.slots[owner];
        }
        let slot = state.slots.get_mut(owner).unwrap();
        if actual.local > slot.reserved.max(slot.local) {
            drop(state);
            panic!("local tier exceeds this registration's offer");
        }
        let retry = active.is_none() && self.denied && slot.reserved == 0;
        let keep = unplanned && active.is_none() && !self.offered;
        *slot = actual;
        if !retry && !keep {
            state.withdraw(*owner);
        }
        self.finished = true;
        Decision {
            retry_at: retry.then(|| self.now.saturating_add(RETRY_MS)),
            unsatisfiable: self.unsatisfiable,
        }
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        if !self.finished {
            let Admission { pool, owner } = &*self.admission;
            let mut state = pool.state.lock().unwrap();
            state.slots.get_mut(owner).unwrap().reserved = 0;
            state.withdraw(*owner);
        }
    }
}
