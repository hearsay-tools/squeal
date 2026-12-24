//! The in-memory exchange between owner steps and the host agent (032-365).
//! Owners and the agent meet only under the clone's pool mutex: no I/O, no
//! wait and no foreign call happens here. See `NOTES.md` beside this file.

mod exchange;
mod lost;
mod owner;
mod types;
pub use exchange::{Exchange, Wake};
pub(super) use owner::Cap;
pub use types::{Answer, Limits, Notice, Prepared, Purpose, Reply, Root, Stats};

use super::{RunId, host};
use std::{collections::BTreeMap, sync::Arc};

/// The flight id of a registration's analysis (lint) demand. Planner
/// demands use 0, a return its dispatch generation.
pub(super) const ANALYSIS: u64 = u64::MAX;
/// What a staged demand's interest lasts without a real offer (the clone
/// queue's `WAIT_INTEREST_MS`).
const INTEREST_MS: u64 = super::WAIT_INTEREST_MS;

struct Wanted {
    flight: u64,
    generation: u64,
    ask: host::Ask,
    expires: u64,
    sent: bool,
    answer: Option<Answer>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Staged,
    /// Claimed by a turn, not yet settled. Never expires.
    Claimed,
    /// A running tier's lease. Ends at its ack, away or retirement.
    Held,
}

struct Hold {
    token: u64,
    flight: u64,
    tier: Option<RunId>,
    generation: u64,
    grant: usize,
    stage: Stage,
    claim_sent: bool,
    sent_grant: usize,
}

#[derive(Default)]
struct RootState {
    known: bool,
    retired: bool,
    limits: Option<Limits>,
    wanted: Vec<Wanted>,
    holds: Vec<Hold>,
    withdrawn: Vec<u64>,
    releases: Vec<u64>,
    /// Lint workers that hold no permit: edits, and parts of a clone
    /// without the pool.
    analysis: usize,
    running_sent: usize,
    quiet: usize,
    quiet_sent: usize,
    failed: bool,
    /// What the last look read.
    gate: Option<host::Gate>,
    /// Why the root's pool cannot be used now.
    trouble: Option<Arc<str>>,
    /// Told of each answer to the planner.
    alarm: Option<Alarm>,
}
type Alarm = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub(super) struct Bridge {
    roots: BTreeMap<u64, RootState>,
    generation: u64,
    dirty: bool,
    /// Set by a submitter's `Wake::kick`; only the agent's `wait` clears it.
    kicked: bool,
    /// Why no agent answers (`lost.rs`).
    lost: Option<Arc<str>>,
    stats: Stats,
}

impl Bridge {
    fn wake(&mut self) {
        if !self.dirty {
            self.dirty = true;
            self.stats.wakes += 1;
        }
    }

    /// What ends the agent's sleep.
    pub(super) fn work(&self) -> bool {
        self.dirty || self.kicked
    }

    /// The root's workers without permits may have changed: the agent
    /// re-reads.
    pub(in crate::capacity) fn touch(&mut self) {
        self.wake();
    }

    pub(super) fn register(&mut self, owner: u64) {
        self.roots.insert(owner, RootState::default());
    }

    /// Releases every token and drops every demand. A root the agent never
    /// heard of goes at once, so registration churn stays bounded.
    pub(super) fn retire(&mut self, owner: u64) {
        let Some(root) = self.roots.get_mut(&owner) else {
            return;
        };
        if !root.known {
            self.roots.remove(&owner);
            return;
        }
        for flight in root.wanted.iter().map(|w| w.flight).collect::<Vec<_>>() {
            self.withdraw(owner, flight);
        }
        let root = self.roots.get_mut(&owner).unwrap();
        root.retired = true;
        // An analysis permit may outlive its registration: its token stays
        // held until the permit drops, and `Retired` waits for it.
        let (lint, slot): (Vec<Hold>, Vec<Hold>) =
            root.holds.drain(..).partition(|h| h.flight == ANALYSIS);
        root.holds = lint;
        self.stats.releases += slot.len() as u64;
        root.releases.extend(slot.into_iter().map(|h| h.token));
        self.wake();
    }

    /// A submitter's limits, set once while the root is live. The root
    /// stays unknown: only the agent's registration or poll makes it known.
    fn prepare(&mut self, owner: u64, limits: Limits) -> Prepared {
        match self.roots.get_mut(&owner).filter(|r| !r.retired) {
            None => Prepared::Gone,
            Some(r) if r.limits.is_some() => Prepared::Duplicate,
            Some(r) => {
                r.limits = Some(limits);
                Prepared::Fresh
            }
        }
    }

    pub(super) fn on_answer(&mut self, owner: u64, alarm: Alarm) {
        if let Some(root) = self.roots.get_mut(&owner) {
            root.alarm = Some(alarm);
        }
    }

    /// Whom to tell that `generation` was answered: only a planner waits
    /// between its steps. A return or a lint part asks from its own thread.
    fn alarm(&self, owner: u64, generation: u64) -> Option<Alarm> {
        let root = self.roots.get(&owner)?;
        let asked = |w: &&Wanted| w.generation == generation;
        (root.wanted.iter().find(asked)?.flight == 0)
            .then(|| root.alarm.clone())
            .flatten()
    }

    fn live(&self, owner: u64) -> bool {
        self.roots.get(&owner).is_some_and(|r| !r.retired)
    }

    fn kick(&mut self) {
        if !self.kicked {
            self.kicked = true;
            self.stats.kicks += 1;
        }
    }

    pub(super) fn limits(&self, owner: u64) -> Option<Limits> {
        self.roots.get(&owner)?.limits
    }

    pub(super) fn failed(&self, owner: u64) -> bool {
        self.roots.get(&owner).is_some_and(|r| r.failed)
    }

    /// Whether this waiter's live demand was refused by the host.
    pub(super) fn refused(&self, owner: u64, flight: u64) -> bool {
        self.roots.get(&owner).is_some_and(|r| {
            r.wanted
                .iter()
                .any(|w| w.flight == flight && w.answer == Some(Answer::Busy))
        })
    }

    pub(super) fn quiet(&mut self, owner: u64, files: usize) {
        if let Some(root) = self.roots.get_mut(&owner)
            && root.quiet != files
        {
            root.quiet = files;
            self.wake();
        }
    }

    /// A lint worker without a permit starts (`add`) or ends.
    pub(super) fn analysis(&mut self, owner: u64, add: bool) {
        if let Some(root) = self.roots.get_mut(&owner).filter(|r| !r.retired) {
            root.analysis = if add {
                root.analysis.saturating_add(1)
            } else {
                root.analysis.saturating_sub(1)
            };
            self.wake();
        }
    }

    /// Drops a demand. A sent one without a stage is withdrawn; its
    /// unclaimed stage, if any, is released.
    pub(super) fn withdraw(&mut self, owner: u64, flight: u64) {
        let Some(root) = self.roots.get_mut(&owner) else {
            return;
        };
        let Some(i) = root.wanted.iter().position(|w| w.flight == flight) else {
            return;
        };
        let gone = root.wanted.remove(i);
        let staged = root
            .holds
            .iter()
            .position(|h| h.generation == gone.generation && h.stage == Stage::Staged);
        if let Some(h) = staged {
            let token = root.holds.remove(h).token;
            root.releases.push(token);
            self.stats.releases += 1;
        } else if gone.sent {
            root.withdrawn.push(gone.generation);
        } else {
            return;
        }
        self.wake();
    }

    /// Ends every demand whose interest lapsed at `clock`.
    pub(super) fn expire(&mut self, clock: u64) {
        let lapsed: Vec<(u64, u64)> = (self.roots.iter())
            .flat_map(|(o, r)| {
                (r.wanted.iter())
                    .filter(|w| w.expires <= clock)
                    .map(move |w| (*o, w.flight))
            })
            .collect();
        for (owner, flight) in lapsed {
            self.withdraw(owner, flight);
        }
    }

    /// Whether `tier` runs on the agent's permits.
    pub(super) fn holds(&self, owner: u64, tier: RunId) -> bool {
        let root = self.roots.get(&owner);
        root.is_some_and(|r| r.holds.iter().any(|h| h.tier == Some(tier)))
    }

    /// The turn's claim belongs to the tier it started.
    pub(super) fn adopt(&mut self, owner: u64, tier: RunId) {
        let Some(root) = self.roots.get_mut(&owner) else {
            return;
        };
        for h in &mut root.holds {
            if h.flight != ANALYSIS && h.stage == Stage::Claimed && h.tier.is_none() {
                h.tier = Some(tier);
            }
        }
    }

    /// The lease of `tier` follows its clone charge of `local` workers; None
    /// is a turn's claim that started nothing. Zero releases it; fewer
    /// shrinks it. `keep` names the token to keep when a return replaced the
    /// lease; the tier's other tokens are released.
    pub(super) fn sync(
        &mut self,
        owner: u64,
        tier: Option<RunId>,
        local: usize,
        keep: Option<u64>,
    ) {
        let Some(root) = self.roots.get_mut(&owner) else {
            return;
        };
        let slot = |h: &Hold| h.flight != ANALYSIS && h.stage != Stage::Staged && h.tier == tier;
        let kept = keep
            .filter(|t| root.holds.iter().any(|h| h.token == *t && slot(h)))
            .or_else(|| {
                (root.holds.iter().filter(|h| slot(h)))
                    .map(|h| h.token)
                    .max()
            })
            .filter(|_| local > 0);
        let mut changed = false;
        let mut released = 0;
        root.holds.retain(|h| {
            let gone = slot(h) && Some(h.token) != kept;
            if gone {
                root.releases.push(h.token);
                released += 1;
            }
            !gone
        });
        if let Some(h) = root.holds.iter_mut().find(|h| Some(h.token) == kept) {
            if local < h.grant {
                h.grant = local;
                changed = true;
            }
            h.stage = Stage::Held;
        }
        self.stats.releases += released;
        if changed || released > 0 {
            self.wake();
        }
    }
}
