//! `worktrees` rows (`fromRow` in `src/core/store/repos/worktrees.ts`).

use super::codec::{integer, integer_or_null, text, text_or_null};
use crate::{Snapshot, StoreError};

/// The daemon a worktree row records: set while `daemon_socket` is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaemonRecord {
    pub socket_path: String,
    pub started_at: i64,
    pub heartbeat_at: i64,
    pub heartbeat_interval_ms: i64,
    pub squeal_version: String,
}

/// A registered worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeRecord {
    pub id: String,
    pub root: String,
    pub common_dir: String,
    pub is_main: bool,
    pub registered_at: i64,
    pub daemon: Option<DaemonRecord>,
    /// The last heartbeat of a daemon that left: kept with no socket.
    pub last_heartbeat_at: Option<i64>,
}

const COLUMNS: [&str; 10] = [
    "id",
    "root",
    "common_dir",
    "is_main",
    "registered_at",
    "daemon_socket",
    "daemon_started_at",
    "daemon_heartbeat_at",
    "daemon_heartbeat_interval_ms",
    "daemon_version",
];

/// The worktree `id`; `None` when it is not registered.
pub fn worktree(s: &Snapshot<'_>, id: &str) -> Result<Option<WorktreeRecord>, StoreError> {
    let rows = s.select("worktrees", &COLUMNS, "WHERE id = ?1", [id])?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let socket = text_or_null(s, row, "daemon_socket")?;
    let heartbeat = integer_or_null(s, row, "daemon_heartbeat_at")?;
    let daemon = match socket {
        None => None,
        Some(socket_path) => Some(DaemonRecord {
            socket_path,
            started_at: integer(s, row, "daemon_started_at")?,
            heartbeat_at: integer(s, row, "daemon_heartbeat_at")?,
            heartbeat_interval_ms: integer(s, row, "daemon_heartbeat_interval_ms")?,
            squeal_version: text(s, row, "daemon_version")?,
        }),
    };
    Ok(Some(WorktreeRecord {
        id: text(s, row, "id")?,
        root: text(s, row, "root")?,
        common_dir: text(s, row, "common_dir")?,
        is_main: integer(s, row, "is_main")? != 0,
        registered_at: integer(s, row, "registered_at")?,
        last_heartbeat_at: if daemon.is_none() { heartbeat } else { None },
        daemon,
    }))
}
