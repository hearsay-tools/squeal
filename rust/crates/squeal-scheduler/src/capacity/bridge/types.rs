//! What the bridge and the host agent say to each other.

use super::{ANALYSIS, host};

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
    pub(super) fn of(flight: u64) -> Self {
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
    /// Submitters' wakes (each false-to-true of the kick flag).
    pub kicks: u64,
    /// Times the agent's thread woke in `wait` with nothing to do, also at the
    /// end of its time.
    pub empty_wakes: u64,
}

/// What `Wake::prepare` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prepared {
    /// The root's limits are set now.
    Fresh,
    /// The root already had limits: nothing changed.
    Duplicate,
    /// The `Admission` belongs to another pool, or its root retired:
    /// nothing set.
    Gone,
}
