use super::bridge::Cap;
use super::*;
use crate::Work;

/// The runner may give a local grant back and later fall back to local execution.
/// A token ends at terminal ack, not when the remote call returns.
#[derive(Clone)]
pub struct Handoff {
    pool: Capacity,
    owner: u64,
}

/// One dispatch's local permits (`TierPermits`, 0.1.812). Not cloneable.
/// Dropping it ends its wait, never a charge: settlement or ack does that.
pub struct Permit {
    handoff: Handoff,
    generation: u64,
    entitlement: Entitlement,
}

/// What a dispatch may hold here, fixed when it starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entitlement {
    kind: Kind,
    held: Held,
    want: usize,
    least: usize,
    /// The host policy it was picked under (`Tier::pool`). A return asks
    /// the host's fast lane with this kind (TS `TierPermits.back`).
    pool: crate::PoolAsk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Lease(usize),
    Unleased(usize),
    Nothing,
}

/// The answer to one look. Busy is temporary contention; a future host
/// pool's failure must be a separate answer, not Busy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    /// Run with this many leased workers: kept from dispatch or taken now.
    Leased(usize),
    /// Run on the tier's unleased charge (an edit or batch fallback).
    Unleased(usize),
    /// Look again; this return keeps its place while it keeps looking.
    Busy,
    /// Its minimum exceeds this clone's limit: no lease here ever fits.
    Unsatisfiable,
    /// The dispatch was acknowledged, replaced or its registration dropped.
    Retired,
}

/// The pool's record of the current dispatch. `changed` tells settlement
/// to adopt the slot as moved instead of the tier's allocation.
pub(super) struct Transfer {
    generation: u64,
    pub(super) changed: bool,
    held: Held,
    /// What the next leased return asks: the last grant given back.
    want: usize,
    /// What `back` took, which `cancel` returns.
    again: bool,
}

impl Entitlement {
    /// `works` are the tier's selected files, for their local runner width
    /// (`widest` and `fewest`, `tiers.ts`), as `width.rs` asks for a tier.
    pub fn of(tier: &Tier, works: &[&Work]) -> Self {
        let files = tier.files.len().max(1);
        let width = |grant| works.iter().map(|w| w.width(grant)).max().unwrap_or(1);
        let (want, least) = if works.iter().any(|w| w.slot.is_some()) {
            (1, 1)
        } else {
            (width(files).min(files), width(1).min(files))
        };
        let (held, want, least) = match tier.allocation {
            Allocation::Local(n) => (Held::Lease(n), n, least.min(n)),
            Allocation::Unleased => (Held::Unleased(files), files, least),
            // An explicit group request runs without a grant here (its
            // direct start is Unleased), so its return does too.
            Allocation::Remote(_) if tier.pool.explicit => (Held::Nothing, files, least),
            Allocation::Remote(_) => (Held::Nothing, want, least),
        };
        Self {
            kind: tier.kind,
            held,
            want,
            least,
            pool: tier.pool,
        }
    }
    /// The host policy a return asks under.
    pub fn pool(&self) -> crate::PoolAsk {
        self.pool
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    /// False for an unleased start, which neither waits nor sizes a grant.
    pub fn leased(&self) -> bool {
        !matches!(self.held, Held::Unleased(_)) && !self.pool.explicit
    }
}

impl Admission {
    pub fn handoff(&self) -> Handoff {
        Handoff {
            pool: self.pool.clone(),
            owner: self.owner,
        }
    }
}

impl State {
    pub(super) fn retire_flight(&mut self, owner: u64) {
        if let Some(t) = self.transfers.remove(&owner)
            && let Some(b) = &mut self.bridge
        {
            b.withdraw(owner, t.generation);
        }
        self.waiting.retain(|w| w.owner != owner || w.flight == 0);
    }
}

impl Handoff {
    /// A new dispatch retires the previous one, its wait included.
    pub fn flight(&self, entitlement: Entitlement) -> Permit {
        let mut state = self.pool.state.lock().unwrap();
        state.sequence = state.sequence.checked_add(1).expect("capacity generation");
        let generation = state.sequence;
        if state.slots.contains_key(&self.owner) {
            state.retire_flight(self.owner);
            let transfer = Transfer {
                generation,
                changed: false,
                held: entitlement.held,
                want: entitlement.want,
                again: false,
            };
            state.transfers.insert(self.owner, transfer);
        }
        Permit {
            handoff: self.clone(),
            generation,
            entitlement,
        }
    }

    /// A concurrent edit costs unleased width without taking over the
    /// batch's transfer generation. The next finish reconciles either ack.
    pub fn beside(&self, edit: &Tier) {
        let mut state = self.pool.state.lock().unwrap();
        if state.slots.contains_key(&self.owner) {
            state.beside.insert(self.owner, (edit.id, edit.files.len()));
            state.bridge.as_mut().map(super::bridge::Bridge::touch);
        }
        drop(state);
        self.pool.signal.notify_all();
    }

    pub fn acknowledged(&self, id: super::super::RunId) {
        let mut state = self.pool.state.lock().unwrap();
        if let Some((edit, _)) = state.beside.remove(&self.owner)
            && edit != id
        {
            // Batch acked first. The surviving edit becomes the primary
            // unleased tier; a late fallback cannot reclaim its slot.
            state.retire_flight(self.owner);
        }
        state.bridge.as_mut().map(super::bridge::Bridge::touch);
        drop(state);
        self.pool.signal.notify_all();
    }

    /// Whether the host pool failed for this registration's last answer.
    pub fn host_failed(&self) -> bool {
        let state = self.pool.state.lock().unwrap();
        state.bridge.as_ref().is_some_and(|b| b.failed(self.owner))
    }
}

impl Permit {
    pub fn entitlement(&self) -> Entitlement {
        self.entitlement
    }

    /// Give back what this dispatch holds here. Idempotent.
    pub fn away(&self) {
        self.with(|state, owner, transfer| {
            leave(state, owner, transfer.generation);
            give_back(state, owner, transfer);
        });
    }

    /// Withdraw a wait, or return what `back` took before the run started.
    /// A lease the dispatch started with stays the tier's.
    pub fn cancel(&self) {
        self.with(|state, owner, transfer| {
            leave(state, owner, transfer.generation);
            if transfer.again {
                give_back(state, owner, transfer);
            }
        });
    }

    /// Never waits inside the pool. Busy keeps a place in the clone queue
    /// for `WAIT_INTEREST_MS` of the engines' clock; each look renews it.
    pub fn back(&self) -> Back {
        let limit = self.handoff.pool.limit;
        let urgent = matches!(self.entitlement.kind, Kind::Edit | Kind::Batch);
        let unleased = !self.entitlement.leased();
        let entitled = self.entitlement.want;
        let least = self.entitlement.least;
        let kind = self.entitlement.pool.kind;
        let answer = self.with(|state, owner, t| match t.held {
            Held::Lease(n) => Back::Leased(n),
            Held::Unleased(n) => Back::Unleased(n),
            Held::Nothing if unleased => {
                state.slots.insert(owner, unleased_usage(entitled));
                (t.held, t.changed, t.again) = (Held::Unleased(entitled), true, true);
                Back::Unleased(entitled)
            }
            Held::Nothing => {
                let want = t.want.max(1);
                let least = least.min(want).max(1);
                let bridge = state.bridge.as_ref();
                let most = bridge
                    .and_then(|b| b.limits(owner))
                    .map_or(limit, |l| l.most.clamp(1, limit));
                if least > most {
                    leave(state, owner, t.generation);
                    return Back::Unsatisfiable;
                }
                let clock = state.clock;
                let asked = host::Ask {
                    want,
                    lane: host::Lane::Fast,
                    least,
                    kind,
                };
                let head = state.first(owner, t.generation, urgent, clock);
                // The slot may still hold this dispatch's own reservation.
                let before = std::mem::take(state.slots.get_mut(&owner).unwrap());
                let free = if head { state.free(limit) } else { 0 };
                let cap = (state.bridge.as_ref())
                    .map_or(Cap::Clone, |b| b.look(owner, t.generation, asked, clock));
                let width = match cap {
                    Cap::Clone if free >= least => want.min(free),
                    Cap::Staged { grant, .. } if free >= least && grant >= least => {
                        want.min(free).min(grant)
                    }
                    _ => {
                        state.slots.insert(owner, before);
                        if let Some(b) = &mut state.bridge
                            && (free >= least || b.wants(owner, t.generation, asked))
                        {
                            b.want(owner, t.generation, asked, clock);
                        }
                        return Back::Busy;
                    }
                };
                let next = Usage {
                    local: width,
                    ..Usage::default()
                };
                state.slots.insert(owner, next);
                leave(state, owner, t.generation);
                if let (Some(b), Cap::Staged { token, .. }) = (&mut state.bridge, cap) {
                    b.claim(owner, token);
                    b.sync(owner, width, 0, Some(token));
                } else if let Some(b) = &mut state.bridge {
                    b.sync(owner, width, 0, None);
                }
                (t.held, t.changed, t.again) = (Held::Lease(width), true, true);
                Back::Leased(width)
            }
        })
        .unwrap_or(Back::Retired);
        self.handoff.pool.signal.notify_all();
        answer
    }

    fn with<T>(&self, f: impl FnOnce(&mut State, u64, &mut Transfer) -> T) -> Option<T> {
        let Handoff { pool, owner } = &self.handoff;
        let mut state = pool.state.lock().unwrap();
        let mut transfer = state.transfers.remove(owner)?;
        if transfer.generation != self.generation {
            state.transfers.insert(*owner, transfer);
            return None;
        }
        let answer = f(&mut state, *owner, &mut transfer);
        state.transfers.insert(*owner, transfer);
        Some(answer)
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        let Handoff { pool, owner } = &self.handoff;
        if let Ok(mut state) = pool.state.lock() {
            leave(&mut state, *owner, self.generation);
        }
    }
}

fn unleased_usage(width: usize) -> Usage {
    Usage {
        unleased: width,
        ..Usage::default()
    }
}

fn leave(state: &mut State, owner: u64, generation: u64) {
    state
        .waiting
        .retain(|w| w.owner != owner || w.flight != generation);
    if let Some(b) = &mut state.bridge {
        b.withdraw(owner, generation);
    }
}

/// TS `TierPermits.away`: the next return asks at most what it gave back.
fn give_back(state: &mut State, owner: u64, t: &mut Transfer) {
    if let Held::Lease(n) = t.held {
        t.want = n;
    }
    if t.held != Held::Nothing {
        state.slots.insert(owner, Usage::default());
        (t.held, t.changed) = (Held::Nothing, true);
        if let Some(b) = &mut state.bridge {
            b.sync(owner, 0, 0, None);
            b.touch();
        }
    }
    t.again = false;
}
