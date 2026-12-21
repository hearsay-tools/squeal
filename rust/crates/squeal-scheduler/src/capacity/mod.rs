//! Clone-local admission for independent engine loops.
//! See `NOTES.md` for the step, ack and teardown contract.

mod analysis;
mod bridge;
mod entitlement;
mod handoff;
pub mod host;
mod turn;
use super::{Allocation, Ask, Grant, Kind, Tier};
pub use analysis::{Analysis, AnalysisPermit, AnalysisWait};
pub use bridge::{Answer, Exchange, Limits, Notice, Prepared, Purpose, Reply, Root, Stats, Wake};
pub use handoff::{Back, Entitlement, Handoff, Permit};
use std::collections::{BTreeMap, VecDeque};
use std::num::NonZeroUsize;
use std::sync::{Arc, Condvar, Mutex};
pub use turn::{Decision, Turn};

const RETRY_MS: u64 = 25;

/// Whether a planner ask's `least` is a runner floor. `width.rs` builds
/// every Turn, Backlog and Batch ask, with `least` the files' runner width
/// at one worker (`Work::min_workers`, under the file count; 1 for a slot);
/// `groups.rs` builds only Slow asks, whose `least` is the group's workers
/// per file, a multiplier this never clamps. Edits ask nothing.
fn runner_floor(kind: Kind) -> bool {
    matches!(kind, Kind::Turn | Kind::Backlog | Kind::Batch)
}
const WAIT_INTEREST_MS: u64 = 250;

/// One clone. Cloning the handle shares the same budget and waiter order.
#[derive(Clone)]
pub struct Capacity {
    limit: usize,
    registrations: usize,
    state: Arc<Mutex<State>>,
    /// Wakes the host agent; owners only notify it, never wait on it.
    signal: Arc<Condvar>,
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
    /// The execution-host term; None for a clone-only pool.
    bridge: Option<bridge::Bridge>,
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

    /// The one clock and expiry owner of the host term: observe `now`, then
    /// end every demand (and its unclaimed stage) that lapsed on the clone
    /// clock, before any look, renewal or reply. Claims never lapse.
    fn host_clock(&mut self, now: u64) -> u64 {
        self.observe(now);
        if let Some(b) = &mut self.bridge {
            b.expire(self.clock);
        }
        self.clock
    }

    // FIFO within each priority. Don't let a stream of small asks starve a
    // wider head. A waiter stalled outside the scheduler loses only its place.
    // A registration has at most two entries: its planner and one return.
    fn first(&mut self, owner: u64, flight: u64, urgent: bool, now: u64) -> bool {
        let me = |w: &Waiter| w.owner == owner && w.flight == flight;
        // A waiter the host refused keeps its place but is passed over (H2).
        let parked = |w: &Waiter, b: &Option<bridge::Bridge>| {
            !me(w) && b.as_ref().is_some_and(|b| b.refused(w.owner, w.flight))
        };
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
        let open = || self.waiting.iter().filter(|w| !parked(w, &self.bridge));
        open()
            .find(|w| w.urgent)
            .or_else(|| open().next())
            .is_some_and(me)
    }
}

impl Capacity {
    pub fn new(limit: NonZeroUsize, registrations: NonZeroUsize) -> Self {
        Self {
            limit: limit.get(),
            registrations: registrations.get(),
            state: Arc::default(),
            signal: Arc::default(),
        }
    }

    /// A pool whose leased asks also need the execution host's permits,
    /// staged by the one agent holding the returned `Exchange`.
    pub fn with_host(limit: NonZeroUsize, registrations: NonZeroUsize) -> (Self, Exchange) {
        let pool = Self::new(limit, registrations);
        pool.state.lock().unwrap().bridge = Some(bridge::Bridge::default());
        let exchange = Exchange::new(pool.state.clone(), pool.signal.clone());
        (pool, exchange)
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
        if let Some(b) = &mut state.bridge {
            b.register(owner);
        }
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
        if let Some(b) = &mut state.bridge {
            b.retire(self.owner);
        }
        drop(state);
        self.pool.signal.notify_all();
    }
}

impl Admission {
    /// `now` is absolute monotonic ms, shared across the clone.
    pub fn turn(&mut self, now: u64) -> Turn<'_> {
        Turn::new(self, now)
    }

    /// This incarnation's id for the host agent. Never reused.
    pub fn root(&self) -> Root {
        Root(self.owner)
    }

    /// This registration's lanes wait for quiet with `files` backlog files
    /// (TS `expectBacklog`); 0 ends it. Memory only: the agent states it.
    pub fn expect_backlog(&self, files: usize) {
        let mut state = self.pool.state.lock().unwrap();
        if let Some(b) = &mut state.bridge {
            b.quiet(self.owner, files);
        }
        drop(state);
        self.pool.signal.notify_all();
    }
}
