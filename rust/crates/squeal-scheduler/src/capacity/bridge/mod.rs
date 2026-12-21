//! The in-memory exchange between owner steps and the host agent (032-365).
//! Owners and the agent meet only under the clone's pool mutex: no I/O, no
//! wait and no foreign call happens here. See `NOTES.md` beside this file.

mod exchange;
mod owner;
pub use exchange::Exchange;
pub(super) use owner::Cap;

use super::host;
use std::collections::BTreeMap;

/// The flight id of a registration's analysis (lint) demand. Planner
/// demands use 0, a return its dispatch generation.
pub(super) const ANALYSIS: u64 = u64::MAX;
/// What a staged demand's interest lasts without a real offer (the clone
/// queue's `WAIT_INTEREST_MS`).
const INTEREST_MS: u64 = super::WAIT_INTEREST_MS;

/// One incarnation, as the agent names it. Never reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Root(pub u64);

/// Whose demand: the engine's planner, a returning dispatch, or analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Planner,
    /// A routed dispatch falling back here, by its `Handoff` generation.
    Return(u64),
    Analysis,
}

impl Purpose {
    fn of(flight: u64) -> Self {
        match flight {
            0 => Self::Planner,
            ANALYSIS => Self::Analysis,
            g => Self::Return(g),
        }
    }
}

/// A root's permanent widths from its host policy (`Pool::most`, and the
/// backlog budget denominator: background share slots under the project cap).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub most: usize,
    pub budget: usize,
}

/// The agent's answer to a look that took nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// TS's ungranted wait: busy permits, share or gate.
    Busy,
    /// Explicit pool I/O failure (TS `TierCapacity.take` catch, C10): the
    /// demand runs on clone accounting alone. Never a timeout, a delay, a
    /// mismatch, an unknown root or a stale reply.
    Failed,
}

/// Whether the bridge took a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Installed,
    /// The demand is gone, replaced or already answered. For `staged`,
    /// release the token now; for `refused`, withdraw that generation.
    Stale,
}

/// What the agent must do, read by `Exchange::poll`. Per root, in order:
/// withdrawals, releases, claims, shrinks, demands, CPU, quiet, retirement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// A sent demand without a stage ended: withdraw it (363 `withdraw`).
    Withdrawn { root: Root, generation: u64 },
    /// Close this token's permits (unclaimed stage, settlement, ack, away).
    Release { root: Root, token: u64 },
    /// The owner took this stage (363 `claim`); it no longer expires.
    Claimed {
        root: Root,
        generation: u64,
        token: u64,
    },
    /// Keep at most `workers` of this token's permits.
    Shrink {
        root: Root,
        token: u64,
        workers: usize,
    },
    /// Look for this demand. A larger generation than any before it.
    Demand {
        root: Root,
        generation: u64,
        purpose: Purpose,
        ask: host::Ask,
    },
    /// The root's unleased workers (edits, fallbacks, analysis edits) now.
    Running { root: Root, workers: usize },
    /// The root's quiet backlog files now (363 `expect_backlog`).
    Quiet { root: Root, files: usize },
    /// The incarnation ended; its tokens were released above.
    Retired { root: Root },
}

/// Counts for cadence checks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub polls: u64,
    /// Times the agent had new work (each false-to-true of the wake flag).
    pub wakes: u64,
    pub generations: u64,
    pub claims: u64,
    pub releases: u64,
    pub failures: u64,
}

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
    /// A running tier's lease. Ends at settlement, ack, away or retirement.
    Held,
}

struct Hold {
    token: u64,
    flight: u64,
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
    edits: usize,
    running_sent: usize,
    quiet: usize,
    quiet_sent: usize,
    failed: bool,
}

#[derive(Default)]
pub(super) struct Bridge {
    roots: BTreeMap<u64, RootState>,
    generation: u64,
    dirty: bool,
    stats: Stats,
}

impl Bridge {
    fn wake(&mut self) {
        if !self.dirty {
            self.dirty = true;
            self.stats.wakes += 1;
        }
    }

    /// The root's unleased workers may have changed: the agent re-reads.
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
        let tokens: Vec<u64> = root.holds.drain(..).map(|h| h.token).collect();
        self.stats.releases += tokens.len() as u64;
        root.releases.extend(tokens);
        self.wake();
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

    pub(super) fn edits(&mut self, owner: u64, add: bool) {
        if let Some(root) = self.roots.get_mut(&owner) {
            root.edits = if add {
                root.edits.saturating_add(1)
            } else {
                root.edits.saturating_sub(1)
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

    /// The slot's lease follows the clone slot: `local + reserved` workers.
    /// Zero releases it; fewer shrinks it. `keep` names the token to keep
    /// when a return replaced the slot; other slot tokens are released.
    pub(super) fn sync(&mut self, owner: u64, local: usize, reserved: usize, keep: Option<u64>) {
        let Some(root) = self.roots.get_mut(&owner) else {
            return;
        };
        let slot = |h: &Hold| h.flight != ANALYSIS && h.stage != Stage::Staged;
        let target = local.saturating_add(reserved);
        let kept = keep
            .filter(|t| root.holds.iter().any(|h| h.token == *t && slot(h)))
            .or_else(|| (root.holds.iter().filter(|h| slot(h))).map(|h| h.token).max())
            .filter(|_| target > 0);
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
            if target < h.grant {
                h.grant = target;
                changed = true;
            }
            if local > 0 {
                h.stage = Stage::Held;
            }
        }
        self.stats.releases += released;
        if changed || released > 0 {
            self.wake();
        }
    }
}
