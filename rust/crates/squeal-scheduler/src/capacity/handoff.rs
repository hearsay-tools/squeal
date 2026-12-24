use super::bridge::Cap;
pub use super::entitlement::Entitlement;
use super::entitlement::Held;
use super::*;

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
    /// Its minimum exceeds this clone's limit and no host limits are
    /// registered: no lease here ever fits. With registered limits a runner
    /// floor runs at the permanent cap instead (decision 19219).
    Unsatisfiable,
    /// The dispatch was acknowledged, replaced or its registration dropped.
    Retired,
}

/// The pool's record of one dispatch, beside its tier's charge.
pub(super) struct Transfer {
    pub(super) generation: u64,
    held: Held,
    /// What the next leased return asks: the last grant given back.
    want: usize,
    /// What `back` took, which `cancel` returns.
    again: bool,
}

impl Admission {
    pub fn handoff(&self) -> Handoff {
        Handoff {
            pool: self.pool.clone(),
            owner: self.owner,
        }
    }
}

impl Handoff {
    /// Charge this dispatch now: it can return before its turn settles. A new
    /// dispatch of the same tier retires the previous one, its wait included.
    pub fn flight(&self, entitlement: Entitlement) -> Permit {
        let mut state = self.pool.state.lock().unwrap();
        state.sequence = state.sequence.checked_add(1).expect("capacity generation");
        let generation = state.sequence;
        if state.slots.contains_key(&self.owner) {
            let (local, unleased) = match entitlement.held {
                Held::Lease(n) => (n, 0),
                Held::Unleased(n) => (0, n),
                Held::Nothing => (0, 0),
            };
            if !state.charge(self.owner, entitlement.run, local, unleased) {
                drop(state);
                panic!("local tier exceeds this registration's offer");
            }
            let transfer = Transfer {
                generation,
                held: entitlement.held,
                want: entitlement.want,
                again: false,
            };
            let slot = state.slots.get_mut(&self.owner).unwrap();
            let charge = slot.tiers.get_mut(&entitlement.run).unwrap();
            if let Some(old) = charge.transfer.replace(transfer) {
                leave(&mut state, self.owner, old.generation);
            }
        }
        Permit {
            handoff: self.clone(),
            generation,
            entitlement,
        }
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
        let run = self.entitlement.run;
        self.with(|state, owner, transfer| {
            leave(state, owner, transfer.generation);
            give_back(state, owner, run, transfer);
        });
    }

    /// Withdraw a wait, or return what `back` took before the run started.
    /// A lease the dispatch started with stays the tier's.
    pub fn cancel(&self) {
        let run = self.entitlement.run;
        self.with(|state, owner, transfer| {
            leave(state, owner, transfer.generation);
            if transfer.again {
                give_back(state, owner, run, transfer);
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
        let run = self.entitlement.run;
        let answer = self
            .with(|state, owner, t| match t.held {
                Held::Lease(n) => Back::Leased(n),
                Held::Unleased(n) => Back::Unleased(n),
                Held::Nothing if unleased => {
                    state.charged(owner, run).unleased = entitled;
                    if let Some(b) = &mut state.bridge {
                        b.touch();
                    }
                    (t.held, t.again) = (Held::Unleased(entitled), true);
                    Back::Unleased(entitled)
                }
                Held::Nothing => {
                    let want = t.want.max(1);
                    let limits = state.bridge.as_ref().and_then(|b| b.limits(owner));
                    let most = limits.map_or(limit, |l| l.most.clamp(1, limit));
                    // `Entitlement::of` is the only source of `least`: the
                    // runner floor, never a group multiplier. With registered
                    // limits it runs at the permanent cap (decision 19219).
                    let least = least.min(want).max(1);
                    let least = limits.map_or(least, |_| least.min(most));
                    if least > most {
                        leave(state, owner, t.generation);
                        return Back::Unsatisfiable;
                    }
                    let clock = state.host_clock(0);
                    let asked = host::Ask {
                        want,
                        lane: host::Lane::Fast,
                        least,
                        kind,
                    };
                    let head = state.first(owner, t.generation, urgent, clock);
                    let free = if head { state.free(limit) } else { 0 };
                    let cap = (state.bridge.as_ref())
                        .map_or(Cap::Clone, |b| b.look(owner, t.generation, asked, clock));
                    let free = if cap == Cap::Clone && state.bridge.is_some() {
                        let budget = limits.map_or(limit, |l| match kind {
                            host::Kind::Backlog => l.budget.clamp(1, most),
                            host::Kind::Checkpoint => most,
                        });
                        free.min(state.alone(budget, least))
                    } else {
                        free
                    };
                    let width = match cap {
                        Cap::Clone if free >= least => want.min(free),
                        Cap::Staged { grant, .. } if free >= least && grant >= least => {
                            want.min(free).min(grant)
                        }
                        _ => {
                            if let Some(b) = &mut state.bridge
                                && (free >= least || b.parked(owner, t.generation, asked))
                            {
                                b.want(owner, t.generation, asked, clock);
                            }
                            return Back::Busy;
                        }
                    };
                    state.charged(owner, run).local = width;
                    // Claim before leaving: leaving drops an unclaimed stage.
                    if let (Some(b), Cap::Staged { token, .. }) = (&mut state.bridge, cap) {
                        b.claim(owner, token, Some(run));
                        b.sync(owner, Some(run), width, Some(token));
                    } else if let Some(b) = &mut state.bridge {
                        b.sync(owner, Some(run), width, None);
                        b.touch();
                    }
                    leave(state, owner, t.generation);
                    (t.held, t.again) = (Held::Lease(width), true);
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
        let run = self.entitlement.run;
        let current = &mut state.slots.get_mut(owner)?.tiers.get_mut(&run)?.transfer;
        let mut transfer = current.take_if(|t| t.generation == self.generation)?;
        let answer = f(&mut state, *owner, &mut transfer);
        state.charged(*owner, run).transfer = Some(transfer);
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

pub(super) fn leave(state: &mut State, owner: u64, generation: u64) {
    state
        .waiting
        .retain(|w| w.owner != owner || w.flight != generation);
    if let Some(b) = &mut state.bridge {
        b.withdraw(owner, generation);
    }
}

/// TS `TierPermits.away`: the next return asks at most what it gave back.
fn give_back(state: &mut State, owner: u64, run: RunId, t: &mut Transfer) {
    if let Held::Lease(n) = t.held {
        t.want = n;
    }
    if t.held != Held::Nothing {
        let charge = state.charged(owner, run);
        (charge.local, charge.unleased) = (0, 0);
        t.held = Held::Nothing;
        if let Some(b) = &mut state.bridge {
            b.sync(owner, Some(run), 0, None);
            b.touch();
        }
    }
    t.again = false;
}
