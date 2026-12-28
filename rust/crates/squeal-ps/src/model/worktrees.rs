//! 032-1095: the worktrees a native clone daemon serves, and the work that waits in each. The
//! daemon holds `<common>/squeal/locks/<worktree id>.sqlite` from before it opens a worktree
//! until it has closed it (`squeal-daemon`'s `root_lock.rs`), so its open files and the lock
//! table say what is open now. The store cannot: a row and its `serving` time outlive the close.

use std::fs;
use std::io::ErrorKind::{NotADirectory, NotFound};
use std::path::Path;

use rusqlite::Connection;

use crate::PsSource;
use crate::model::discover::{FoundDaemon, holds, lock_file_parts};
use crate::model::pids::PidMap;
use crate::model::sql::{all, get};
use crate::model::types::PsUnknown;
use crate::model::work::{PENDING, open_store};
use crate::types::LockEntry;

/// One worktree a native daemon serves. Without a readable store only its id is known.
#[derive(Debug, Clone, PartialEq)]
pub struct ServedWorktree {
    pub id: String,
    pub root: Option<String>,
    /// Test files that wait, and that run.
    pub pending: Option<f64>,
    pub running: Option<f64>,
}

/// By daemon pid; a daemon whose open files cannot be read has no entry.
#[derive(Debug, Default)]
pub struct ServedReading {
    pub served: PidMap<Vec<ServedWorktree>>,
    pub unknown: Vec<PsUnknown>,
}

pub fn read_served(
    source: &dyn PsSource,
    daemons: &[FoundDaemon],
    locks: Option<&[LockEntry]>,
) -> ServedReading {
    let mut out = ServedReading::default();
    for d in daemons.iter().filter(|d| d.is_native()) {
        let pid = squeal_json::number(d.row.pid);
        let mut name = |what: &str, why: &str| {
            let what = format!("daemon {pid} {what}");
            out.unknown.push(PsUnknown::new(what, why));
        };
        let Some(ids) = open_ids(source, d, locks) else {
            let why = "its open files cannot be read, or it ended meanwhile";
            name("worktrees", why);
            name("work", why);
            continue;
        };
        let (rows, why) = match d.store_path.as_deref() {
            Some(path) if !ids.is_empty() => match read_store(path, &ids) {
                Ok(rows) => (rows, None),
                Err(why) => (ids.iter().map(|id| bare(id)).collect(), Some(why)),
            },
            _ => (Vec::new(), None),
        };
        if let Some(why) = why {
            name("worktrees", &why);
            name("work", &why);
        } else if rows.iter().any(|w| w.root.is_none()) {
            let why = "it is opening a worktree that its store does not name yet";
            name("worktrees", why);
            name("work", why);
        }
        let mut rows: Vec<_> = rows.into_iter().filter(|w| !deleted(w)).collect();
        rows.sort_by(|a, b| (&a.root, &a.id).cmp(&(&b.root, &b.id)));
        out.served.insert(d.row.pid, rows);
    }
    out
}

/// The ids whose lock `d` holds. Without a lock table (macOS) an open lock file is the evidence:
/// the daemon closes one that it does not get.
fn open_ids(
    source: &dyn PsSource,
    d: &FoundDaemon,
    locks: Option<&[LockEntry]>,
) -> Option<Vec<String>> {
    let mut ids: Vec<String> = source
        .open_paths(d.row.pid)?
        .iter()
        .filter_map(|path| {
            let (common, id) = lock_file_parts(path)?;
            let own = d.common_dir.as_deref() == Some(common.as_str());
            let held = holds(source, d.row.pid, Some(path), locks) != Some(false);
            (own && held).then_some(id)
        })
        .collect();
    ids.sort();
    ids.dedup();
    Some(ids)
}

fn bare(id: &str) -> ServedWorktree {
    ServedWorktree {
        id: id.to_owned(),
        root: None,
        pending: None,
        running: None,
    }
}

fn read_store(path: &str, ids: &[String]) -> Result<Vec<ServedWorktree>, String> {
    let store = open_store(path)?;
    let db = store.connection();
    let _ = db.execute_batch("BEGIN");
    let rows: Result<Vec<_>, String> = ids.iter().map(|id| read_one(db, id)).collect();
    let _ = db.execute_batch("COMMIT");
    let changed = store.changed();
    store.close();
    if changed {
        return Err(format!(
            "its store {path} changed while it was read without its WAL"
        ));
    }
    rows.map_err(|e| format!("its store {path} cannot be read: {e}"))
}

fn read_one(db: &Connection, id: &str) -> Result<ServedWorktree, String> {
    let Some(row) = get(db, "SELECT root FROM worktrees WHERE id = ?", [id])? else {
        return Ok(bare(id));
    };
    let (mut pending, mut running) = (0.0, 0.0);
    for r in all(db, PENDING, [id])? {
        match r.text("pending")?.as_str() {
            "queued" => pending = r.num("n")?,
            "running" => running = r.num("n")?,
            _ => {}
        }
    }
    Ok(ServedWorktree {
        id: id.to_owned(),
        root: Some(row.text("root")?),
        pending: Some(pending),
        running: Some(running),
    })
}

/// The daemon holds the lock of a deleted worktree until it notices.
fn deleted(w: &ServedWorktree) -> bool {
    w.root.as_deref().is_some_and(|root| {
        fs::symlink_metadata(Path::new(root).join(".git"))
            .is_err_and(|e| matches!(e.kind(), NotFound | NotADirectory))
    })
}
