//! Execution-host admission policy (032-359): the pure part of the TS
//! 0.1.812 per-user permit pool (`src/core/capacity/pool.ts`, 011 C10,
//! 021 D18). No file, lock, clock or `/proc` access: the caller passes the
//! fresh marks, the wall-clock `now` and CPU readings, takes the permits and
//! writes the marks. See `NOTES.md` for the contract and the seam map.

mod admit;
mod cpu;
mod gate;
mod look;
mod pool;
mod share;
mod tiers;

pub use gate::{
    Background, DEFAULT_BACKGROUND_SHARE, background_ceiling, background_of, backlog_share_slots,
    ceiling_refusal_line, gated_cores, gated_permits, is_background_share, refusal_of,
    served_before,
};
pub use look::{Plan, Settled};
pub use pool::{EditId, LeaseId, Pool};
pub use share::{Demand, fair_shares};

/// A mark is fresh while wall-clock now minus its mtime is below this.
pub const MARK_FRESH_MS: i64 = 30_000;
/// A running pool rewrites its mark this often (TS `MARK_REFRESH_MS`).
pub const MARK_REFRESH_MS: i64 = MARK_FRESH_MS / 3;
/// A backlog look re-reads the host once its window is this old.
pub const HOST_WINDOW_MIN_MS: i64 = 1_000;
/// An unchanged quiet demand is rewritten at most this often.
pub const QUIET_DEMAND_WRITE_MS: i64 = 5_000;

/// Whether a mark written at wall-clock `mtime` ms still counts at `now`.
pub fn fresh(mtime: i64, now: i64) -> bool {
    now - mtime < MARK_FRESH_MS
}

/// A user's `capacity.projects` entry: its daemons' cap together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub id: String,
    pub slots: usize,
}

/// A daemon's pool mark, as TS `PoolMark` states it. Missing `cores` and
/// `background` count the grant in their place; `least` 1 is absent.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub id: String,
    pub want: usize,
    pub grant: usize,
    /// Wall-clock epoch ms. Never a monotonic time.
    pub since: Option<i64>,
    pub slow: bool,
    pub least: usize,
    pub project: Option<Project>,
    pub cores: Option<f64>,
    pub background: Option<usize>,
}

impl Mark {
    pub fn demand(&self) -> Demand {
        Demand {
            id: self.id.clone(),
            want: self.want,
            since: self.since,
            slow: self.slow,
            least: self.least,
            project: self.project.clone(),
        }
    }
}

/// One worktree's pool settings, read at start (C10).
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// The worktree id the mark states.
    pub id: String,
    /// `capacity.hostSlots`; 0 counts as 1.
    pub host_slots: usize,
    /// The CPUs the machine reports.
    pub cpus: usize,
    /// `capacity.backgroundShare`; outside 0..=1 counts the default.
    pub background_share: f64,
    pub project: Option<Project>,
    /// Return the ceiling's episode lines.
    pub log: bool,
}

/// Whose tier asks: a fast lane's waiters go before a slow lane's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Fast,
    Slow,
}

/// What the tier runs: `Backlog` sits under the ceiling, `Checkpoint` does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Backlog,
    Checkpoint,
}

/// Why a backlog look got nothing (row 017-37).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Ceiling,
    Share,
    Queue,
}

/// What the last look read (row 011-309).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    pub busy_cores: Option<f64>,
    pub cpus: usize,
    pub host_slots: usize,
    pub grants: usize,
}

/// A tier's request: `want` workers, no fewer than `least`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub want: usize,
    pub lane: Lane,
    pub least: usize,
    pub kind: Kind,
}

/// What the caller does with the worktree's mark file.
#[derive(Clone, Debug, PartialEq)]
pub enum Update {
    Write(Mark),
    Clear,
}

/// The daemon's process tree CPU (TS `TreeCpu`): cores since the last read,
/// `None` at the first read after `reset` or when unreadable.
pub trait TreeCpu {
    fn read(&mut self) -> Option<f64>;
    fn reset(&mut self);
}

/// The host's busy cores since the last read (TS `HostCpu`), `None` at the
/// first read or when unreadable.
pub trait HostCpu {
    fn read(&mut self) -> Option<f64>;
}
