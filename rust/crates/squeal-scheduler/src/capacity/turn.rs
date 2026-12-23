//! One engine step's admission: offers, then settlement against the
//! engine's active tiers. See `NOTES.md` and, for the host term,
//! `bridge/NOTES.md`.

use super::bridge::Cap;
use super::*;

/// At most one engine step. The guard owns no lock, even during launch.
#[must_use = "finish with the engine's active tiers after every step"]
pub struct Turn<'a> {
    admission: &'a mut Admission,
    now: u64,
    offered: bool,
    denied: bool,
    unsatisfiable: Option<Ask>,
    finished: bool,
    /// The stage this turn claimed: (token, policy, grant). Alternatives
    /// with the same policy reuse it up to its grant, never more.
    claimed: Option<(u64, host::Ask, usize)>,
    /// The first denied leased ask set this turn's planner demand.
    demanded: bool,
    /// A lane whose whole-tier minimum exceeded the permanent cap this turn.
    escaped: Option<super::super::Lane>,
    failed: bool,
    waits: Vec<Wait>,
}

/// A denied ask of a tier that needs a lease. A named batch is none: a
/// refused one runs without.
#[derive(Clone, Copy, Debug)]
pub struct Wait {
    pub ask: Ask,
    /// What refused it. `None`: no answer yet, or a sibling is in front.
    pub gate: Option<host::Gate>,
}

#[derive(Debug)]
pub struct Decision {
    /// Min with the engine wake. None means no extra capacity wake.
    pub retry_at: Option<u64>,
    /// First impossible minimum or malformed ask, even if another lane ran.
    pub unsatisfiable: Option<Ask>,
    /// An ask ran on clone accounting alone because the host pool failed
    /// (explicit pool I/O failure only), for a once-per-episode note.
    pub host_failed: bool,
    /// This turn started a tier, so it did not ask for the lanes after it.
    pub started: bool,
    /// This turn's denied asks, for `squeal status`.
    pub waits: Vec<Wait>,
    /// Why the shared pool cannot be used now, for the user's note.
    pub trouble: Option<Arc<str>>,
}

impl<'a> Turn<'a> {
    pub(super) fn new(admission: &'a mut Admission, now: u64) -> Self {
        Self {
            admission,
            now,
            offered: false,
            denied: false,
            unsatisfiable: None,
            finished: false,
            claimed: None,
            demanded: false,
            escaped: None,
            failed: false,
            waits: Vec::new(),
        }
    }
}

impl Turn<'_> {
    /// Pass as the synchronous `step_with` callback. Alternatives in one
    /// decision share one reservation, the largest grant so far, not their sum.
    pub fn offer(&mut self, ask: Ask) -> Option<Grant> {
        self.offered = true;
        let Admission { pool, owner } = &*self.admission;
        let owner = *owner;
        let mut state = pool.state.lock().unwrap();
        let clock = state.host_clock(self.now);
        let limits = state.bridge.as_ref().and_then(|b| b.limits(owner));
        let most = limits.map_or(pool.limit, |l| l.most.clamp(1, pool.limit));
        let full = match (ask.pool.kind, limits) {
            (host::Kind::Backlog, Some(l)) => l.budget.clamp(1, most),
            _ => most,
        };
        // With registered limits a runner floor above the permanent cap
        // runs at the cap (026-33, decision 19219). The agreed minimum
        // sizes the room, the demand and the claim alike.
        let agreed = (limits.is_some() && runner_floor(ask.kind) && ask.least <= ask.want)
            .then(|| ask.least.min(most))
            .filter(|least| *least > 0);
        let least = agreed.unwrap_or(ask.least);
        let grant = |workers, wait| Grant {
            workers,
            full_width: Some(full),
            most: Some(most),
            least: agreed,
            wait,
        };
        // Without registered limits, a whole-tier minimum above the
        // permanent cap: no reservation and no demand; the planner asks
        // again for its head alone (width.rs).
        let whole = matches!(ask.kind, Kind::Backlog | Kind::Turn) && ask.least <= ask.want;
        if whole && least > most && self.escaped != Some(ask.lane) {
            self.escaped = Some(ask.lane);
            return Some(grant(0, false));
        }
        if ask.least == 0 || ask.least > ask.want || least > most {
            self.unsatisfiable.get_or_insert(ask);
            return None;
        }
        let urgent = matches!(ask.kind, Kind::Edit | Kind::Batch);
        let mut available = state.slots[&owner].reserved;
        if available < ask.want && state.first(owner, 0, urgent, self.now) {
            available += state.free(pool.limit);
        }
        let wanted = host::Ask {
            want: ask.want,
            lane: ask.pool.lane,
            least,
            kind: ask.pool.kind,
        };
        let policy = |a: &host::Ask| (a.kind, a.lane);
        let cap = match (&state.bridge, self.claimed) {
            (None, _) => Cap::Clone,
            (Some(_), Some((token, held, staged))) if policy(&held) == policy(&wanted) => {
                Cap::Staged {
                    token,
                    grant: staged,
                }
            }
            (Some(_), Some(_)) => Cap::Pending,
            (Some(b), None) => b.look(owner, 0, wanted, clock),
        };
        // Without the pool the clone's worktrees share its caps themselves.
        let alone = cap == Cap::Clone && state.bridge.is_some();
        if alone {
            available = available.min(state.slots[&owner].reserved + state.alone(full, least));
        }
        let room = available >= least;
        let workers = match cap {
            Cap::Clone if room => available.min(ask.want),
            Cap::Staged { token, grant } if room && grant >= least => {
                if self.claimed.is_none() {
                    state.bridge.as_mut().unwrap().claim(owner, token, None);
                    self.claimed = Some((token, wanted, grant));
                }
                available.min(grant).min(ask.want)
            }
            _ => {
                self.denied = true;
                let own = (alone && !room).then(|| state.own_gate(pool.limit, full));
                let gate = own.or_else(|| state.bridge.as_ref()?.gate(owner));
                if ask.kind != Kind::Batch {
                    self.waits.push(Wait { ask, gate });
                }
                let bridge = state.bridge.as_mut();
                if let Some(b) = bridge
                    && !self.demanded
                    && self.claimed.is_none()
                    && (room || alone || b.parked(owner, 0, wanted))
                {
                    // Only a clone-eligible owner stages (H2); a refused
                    // one renews its place without holding permits.
                    b.want(owner, 0, wanted, clock);
                    self.demanded = true;
                }
                drop(state);
                pool.signal.notify_all();
                return match cap {
                    Cap::Pending | Cap::Staged { .. } if room => Some(grant(0, true)),
                    _ => None,
                };
            }
        };
        self.failed |= cap == Cap::Clone && state.bridge.is_some();
        let slot = state.slots.get_mut(&owner).unwrap();
        slot.reserved = slot.reserved.max(workers);
        state.withdraw(owner);
        drop(state);
        pool.signal.notify_all();
        Some(grant(workers, false))
    }

    /// Reconcile against `active_tiers()` after a step (including no launch),
    /// and on a fresh turn after successful ack. Never infer release from
    /// cancellation, execution status, a writer submission or a timer.
    /// A planned turn without an ask has no demand: it withdraws.
    pub fn finish<'t>(self, active: impl IntoIterator<Item = &'t Tier>) -> Decision {
        self.settle(active, false)
    }

    /// As `finish`, for a step that returned before planning (a timer-only
    /// reconcile, a pending write) or an observation after ack. Demand is
    /// unknown, so a waiter without an offer keeps its place unrenewed: its
    /// next offer renews it, expiry or a planned turn ends it.
    pub fn interrupted<'t>(self, active: impl IntoIterator<Item = &'t Tier>) -> Decision {
        self.settle(active, true)
    }

    fn settle<'t>(
        mut self,
        active: impl IntoIterator<Item = &'t Tier>,
        unplanned: bool,
    ) -> Decision {
        let Admission { pool, owner } = &*self.admission;
        let owner = *owner;
        let mut state = pool.state.lock().unwrap();
        state.observe(self.now);
        let mut ended: Vec<_> = state.slots[&owner].tiers.keys().copied().collect();
        let mut started = false;
        for tier in active {
            ended.retain(|id| *id != tier.id);
            // A routed dispatch charged itself, and may have moved since.
            let (local, unleased) = match tier.allocation {
                Allocation::Local(n) => (n, 0),
                Allocation::Unleased => (0, tier.files.len()),
                Allocation::Remote(_) => (0, 0),
            };
            if !state.charge(owner, tier.id, local, unleased) {
                drop(state);
                panic!("local tier exceeds this registration's offer");
            }
            started |= !std::mem::replace(&mut state.charged(owner, tier.id).settled, true);
        }
        for tier in ended {
            state.retire(owner, tier);
        }
        let retry = !started && self.denied && state.slots[&owner].reserved == 0;
        let keep = unplanned && !started && !self.offered;
        state.settled(owner, retry || keep);
        let trouble = state.bridge.as_ref().and_then(|b| b.trouble(owner));
        drop(state);
        pool.signal.notify_all();
        self.finished = true;
        Decision {
            started,
            waits: std::mem::take(&mut self.waits),
            trouble,
            retry_at: retry.then(|| self.now.saturating_add(RETRY_MS)),
            unsatisfiable: self.unsatisfiable,
            host_failed: self.failed,
        }
    }
}

impl State {
    /// End the planner's reservation, and its place in the queue unless kept.
    fn settled(&mut self, owner: u64, keep: bool) {
        self.slots.get_mut(&owner).unwrap().reserved = 0;
        if !keep {
            self.withdraw(owner);
        }
        if let Some(b) = &mut self.bridge {
            b.sync(owner, None, 0, None);
            if !keep {
                b.withdraw(owner, 0);
            }
        }
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        if !self.finished {
            let Admission { pool, owner } = &*self.admission;
            pool.state.lock().unwrap().settled(*owner, false);
            pool.signal.notify_all();
        }
    }
}
