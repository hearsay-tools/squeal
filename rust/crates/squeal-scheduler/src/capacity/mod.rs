//! Clone-local admission for independent engine loops.
//! See `NOTES.md` for the step, ack and teardown contract.

mod analysis;
mod bridge;
mod entitlement;
mod fallback;
mod handoff;
pub mod host;
mod turn;
use super::{Allocation, Ask, Grant, Kind, RunId, Tier};
pub use analysis::{Analysis, AnalysisPermit, AnalysisWait};
pub use bridge::{Answer, Exchange, Limits, Notice, Prepared, Purpose, Reply, Root, Stats, Wake};
pub use handoff::{Back, Entitlement, Handoff, Permit};
use std::collections::{BTreeMap, VecDeque};
use std::num::NonZeroUsize;
use std::sync::{Arc, Condvar, Mutex};
pub use turn::{Decision, Turn, Wait};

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
    slots: BTreeMap<u64, Slot>,
    waiting: VecDeque<Waiter>,
    /// The execution-host term; None for a clone-only pool.
    bridge: Option<bridge::Bridge>,
}

/// One registration: what its planner holds during a turn, and one charge for
/// every tier it runs, from dispatch to the exact ack.
#[derive(Default)]
struct Slot {
    reserved: usize,
    tiers: BTreeMap<RunId, Charge>,
}

#[derive(Default)]
struct Charge {
    local: usize,
    unleased: usize,
    /// Its turn has ended.
    settled: bool,
    /// A routed dispatch, which can give its width back and ask again.
    transfer: Option<handoff::Transfer>,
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
            total.reserved += slot.reserved;
            for tier in slot.tiers.values() {
                total.local += tier.local;
                total.unleased = total.unleased.saturating_add(tier.unleased);
            }
        }
        total
    }

    /// Turn the planner's reservation into the charge of the tier it started.
    /// False if the tier is wider than that. A tier that has one keeps it. A
    /// turn starts at most one tier, so the rest of the reservation ends.
    #[must_use]
    fn charge(&mut self, owner: u64, tier: RunId, local: usize, unleased: usize) -> bool {
        let slot = self.slots.get_mut(&owner).unwrap();
        if slot.tiers.contains_key(&tier) {
            return true;
        }
        if local > slot.reserved {
            return false;
        }
        slot.reserved = 0;
        let charge = Charge {
            local,
            unleased,
            settled: false,
            transfer: None,
        };
        slot.tiers.insert(tier, charge);
        if let Some(b) = &mut self.bridge {
            b.adopt(owner, tier);
            b.sync(owner, Some(tier), local, None);
            if unleased > 0 || (local > 0 && !b.holds(owner, tier)) {
                b.touch();
            }
        }
        true
    }

    fn charged(&mut self, owner: u64, tier: RunId) -> &mut Charge {
        let slot = self.slots.get_mut(&owner).unwrap();
        slot.tiers.get_mut(&tier).unwrap()
    }

    /// This tier's result was acknowledged, or it never started.
    fn retire(&mut self, owner: u64, tier: RunId) {
        let slot = self.slots.get_mut(&owner).unwrap();
        let Some(charge) = slot.tiers.remove(&tier) else {
            return;
        };
        if let Some(t) = &charge.transfer {
            handoff::leave(self, owner, t.generation);
        }
        if let Some(b) = &mut self.bridge {
            if charge.unleased > 0 || (charge.local > 0 && !b.holds(owner, tier)) {
                b.touch();
            }
            b.sync(owner, Some(tier), 0, None);
        }
    }

    /// The workers of `owner`'s tiers that hold no permit of the shared
    /// pool: unleased ones, and those that started without the pool. A pool
    /// that works again hears of them until each tier's exact end.
    fn without_permits(&self, owner: u64) -> usize {
        let held = |id: &RunId| self.bridge.as_ref().is_some_and(|b| b.holds(owner, *id));
        (self.slots[&owner].tiers.iter())
            .map(|(id, t)| t.unleased + if held(id) { 0 } else { t.local })
            .fold(0, usize::saturating_add)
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
    // A registration has one entry for its planner and one for each return.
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
        state.slots.insert(owner, Slot::default());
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

    /// Wakes the agent if there is something for it, after a change. Every
    /// step of every owner comes here, and most of them change nothing
    /// (032-591).
    fn rouse(&self) {
        let state = self.state.lock().unwrap();
        let work = state.bridge.as_ref().is_some_and(|b| b.work());
        drop(state);
        if work {
            self.signal.notify_all();
        }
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
        if let Some(b) = &mut state.bridge {
            b.retire(self.owner);
        }
        drop(state);
        self.pool.rouse();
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

    /// Calls `f` on the agent's thread at each answer to this registration's
    /// planner, so its next turn need not wait for `retry_at`. Never under a
    /// lock; `f` must not block.
    pub fn on_answer(&self, f: impl Fn() + Send + Sync + 'static) {
        let mut state = self.pool.state.lock().unwrap();
        if let Some(b) = &mut state.bridge {
            b.on_answer(self.owner, Arc::new(f));
        }
    }

    /// Only `files` files of `tier` still run: it returns the permits above
    /// that, and other tiers can have them (TS `executeTier`, row 011-97).
    /// One stays up to the ack. A slow tier's workers are no files.
    pub fn tail(&self, tier: RunId, files: usize) {
        let mut guard = self.pool.state.lock().unwrap();
        let state = &mut *guard;
        let slot = state.slots.get_mut(&self.owner).unwrap();
        let keep = files.max(1);
        let Some(charge) = slot.tiers.get_mut(&tier).filter(|c| c.local > keep) else {
            return;
        };
        charge.local = keep;
        if let Some(b) = &mut state.bridge {
            b.sync(self.owner, Some(tier), keep, None);
            if !b.holds(self.owner, tier) {
                b.touch();
            }
        }
        drop(guard);
        self.pool.rouse();
    }

    /// This registration's lanes wait for quiet with `files` backlog files
    /// (TS `expectBacklog`); 0 ends it. Memory only: the agent states it.
    pub fn expect_backlog(&self, files: usize) {
        let mut state = self.pool.state.lock().unwrap();
        if let Some(b) = &mut state.bridge {
            b.quiet(self.owner, files);
        }
        drop(state);
        self.pool.rouse();
    }
}
