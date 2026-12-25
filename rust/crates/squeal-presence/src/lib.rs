//! Daemon presence and git identity for `status` (spec 032 D10, Slice 1b, row 032-12).
//!
//! [`daemon_view`] decides the daemon's state as `daemonOf` in `src/core/status/snapshot.ts`
//! does (`readPresence` then `statusView`): from the worktree's row, the `meta` marks, the
//! marks beside the daemon lock (`<commonDir>/squeal/locks/<id>.sqlite`) and, exactly where
//! TypeScript asks, the lock probe (`BEGIN EXCLUSIVE` then `ROLLBACK`, which touches no store).
//! Processes and the lock are read through [`Probes`]. [`read_git_head`] reads `HEAD` from the
//! git dir without spawning git, and [`status_identity`] gives the snapshot's identity fields.
//! The golden cases are `test/contracts/presence/presence.jsonl`.

mod decide;
mod facts;
mod git_head;
pub mod host;
mod identity;
mod js;
mod marks;
mod paths;
mod probes;
mod reflog;
mod stored;
mod sys;
mod view;

use std::path::Path;

use squeal_store::repos::WorktreeRecord;
use squeal_store::{Snapshot, StoreError};

pub use decide::Presence;
pub use facts::PresenceFacts;
pub use git_head::{FsCall, read_git_head};
pub use identity::{RevisionCommit, StatusIdentity, status_identity};
pub use js::string_to_number;
pub use marks::{DaemonStart, lock_file_for};
pub use probes::{Life, Probes, System};
pub use reflog::only_switched;
pub use stored::InFlightRun;
pub use view::{DaemonView, Down, MarkedStart, Short, StartMark, Stopping, status_view};

/// How long a spawned daemon may go without a first heartbeat (`DAEMON_START_GRACE_MS`).
pub const DAEMON_START_GRACE_MS: f64 = 10_000.0;
/// How long a start may hold the lock unregistered before it is slow (`DAEMON_START_SLOW_MS`).
pub const DAEMON_START_SLOW_MS: f64 = 6.0 * DAEMON_START_GRACE_MS;
/// A handoff claim's bound past its time (`HANDOFF_BOUND_MS`): the successor's lock wait + 10 s.
pub const HANDOFF_BOUND_MS: f64 = 120_000.0 + 10_000.0;
/// How long a live daemon's change feed may deliver nothing before it is late (`FEED_LATE_MS`).
pub const FEED_LATE_MS: f64 = 60_000.0;
pub use squeal_store::repos::HEARTBEAT_GRACE_INTERVALS;
pub use stored::MAX_PERSISTED_NOTES;

/// `daemonOf`: the daemon of `worktree_id` at `now` as status and its JSON payload say it,
/// `worktree` its row as the snapshot read it. `root_common_dir` is
/// `layout::resolve_common_dir(root)`, the caller's (the code and lint sections read it too):
/// only a worktree with no row finds its lock by it (row 005-108). Runs inside the caller's read
/// transaction; a busy retry of that transaction runs it, and its lock probe, again.
pub fn daemon_view(
    s: &Snapshot<'_>,
    worktree_id: &str,
    now: f64,
    worktree: Option<&WorktreeRecord>,
    root_common_dir: Option<&Path>,
    probes: &dyn Probes,
) -> Result<DaemonView, StoreError> {
    let rowless = match worktree {
        Some(_) => None,
        None => root_common_dir.map(|dir| dir.to_string_lossy().into_owned()),
    };
    let facts = PresenceFacts::new(s, worktree_id, now, worktree, rowless, probes);
    status_view(&Presence::new(facts, now))
}

/// `liveDaemonVersion`: the recorded daemon's version while `view` says it serves (alive and
/// not stopping), the input of `ignoredConfig`.
pub fn live_daemon_version<'w>(
    worktree: Option<&'w WorktreeRecord>,
    view: &DaemonView,
) -> Option<&'w str> {
    if !view.is_alive() || view.stopping().is_some() {
        return None;
    }
    worktree?.daemon.as_ref().map(|d| d.squeal_version.as_str())
}
