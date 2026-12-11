//! `worktrees` rows (`fromRow` in `src/core/store/repos/worktrees.ts`), with the daemon's start
//! token row as `toRecord` reads it.

use squeal_json::{JsString, Value};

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

/// A daemon's start token row (`daemon-token:<id>`) drawn by the registered daemon:
/// `DaemonRecord.token` and `.executable` in TypeScript (task 001-270, row 011-140).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaemonToken {
    pub token: JsString,
    /// The executable the daemon runs, when the row records one as a string.
    pub executable: Option<JsString>,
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
    /// The registered daemon's start token (`toRecord` spreads it into `daemon`); `None` without
    /// a daemon, without the row, or when the row is another registration's or unreadable.
    pub token: Option<DaemonToken>,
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
    let id = text(s, row, "id")?;
    let token = match &daemon {
        Some(d) => daemon_token(s, &id, d)?,
        None => None,
    };
    Ok(Some(WorktreeRecord {
        id,
        root: text(s, row, "root")?,
        common_dir: text(s, row, "common_dir")?,
        is_main: integer(s, row, "is_main")? != 0,
        registered_at: integer(s, row, "registered_at")?,
        last_heartbeat_at: if daemon.is_none() { heartbeat } else { None },
        daemon,
        token,
    }))
}

/// `tokenRowOf(id, startedAt, version)`: the `daemon-token:<id>` row's token and executable when
/// it parses as `toDaemonToken` reads it and the daemon `d` drew it (its `startedAt` and
/// `squealVersion` are `d`'s); `None` otherwise. Every failure to parse is `None`, as the reader
/// catches it.
fn daemon_token(
    s: &Snapshot<'_>,
    id: &str,
    d: &DaemonRecord,
) -> Result<Option<DaemonToken>, StoreError> {
    let Some(raw) = s.meta(&format!("daemon-token:{id}"))? else {
        return Ok(None);
    };
    let Ok(Value::Object(row)) = squeal_json::parse(&raw) else {
        return Ok(None);
    };
    let Some(token) = row.get("token").and_then(Value::as_js_str) else {
        return Ok(None);
    };
    let started = match row.get("startedAt") {
        Some(Value::Int(n)) => *n as f64,
        Some(Value::Real(x)) => *x,
        _ => return Ok(None),
    };
    let version = row.get("squealVersion").and_then(Value::as_js_str);
    if started != d.started_at as f64 || version.is_none_or(|v| *v != *d.squeal_version.as_str()) {
        return Ok(None);
    }
    Ok(Some(DaemonToken {
        token: token.clone(),
        executable: row.get("executable").and_then(Value::as_js_str).cloned(),
    }))
}
