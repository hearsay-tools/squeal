//! `held-commands.ts`'s store and mark reads: the repositories in view, each store's
//! `commandHold` entries and worktree roots, read once and read-only, and the exec marks.

use super::*;

/// `commonDirsOf`: the daemons' repositories, then the current one, each once.
pub(super) fn common_dirs_of(places: &PsPlaces, daemons: &[FoundDaemon]) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    let all = daemons
        .iter()
        .filter_map(|d| d.common_dir.clone())
        .chain(places.common_dir.clone());
    for dir in all {
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs
}

/// `StoreHolds`: the worktrees' roots by id (later rows win, as `Map.set`) and the entries.
pub(super) struct StoreHolds {
    pub(super) roots: Vec<(String, String)>,
    pub(super) entries: Vec<(String, CommandHoldEntry)>,
}

/// `readStore(commonDir)`: none without a store, why it is unknown when unreadable.
pub(super) fn read_store(common_dir: &str) -> Result<StoreHolds, String> {
    let path = store_path_of(common_dir);
    if !Path::new(&path).exists() {
        return Ok(StoreHolds {
            roots: Vec::new(),
            entries: Vec::new(),
        });
    }
    let store = open_store(&path)?;
    let db = store.connection();
    let read = (|| {
        let fail = |e: rusqlite::Error| crate::model::sql::sqlite_message(&e);
        db.execute_batch("BEGIN").map_err(fail)?;
        let roots = roots_of(&all(db, "SELECT id, root FROM worktrees", [])?);
        let rows = all(
            db,
            "SELECT key, value FROM meta WHERE key > ? AND key < ? ORDER BY key",
            [COMMAND_HOLD, AFTER_COMMAND_HOLD],
        )?;
        db.execute_batch("COMMIT").map_err(fail)?;
        Ok::<_, String>(StoreHolds {
            roots,
            entries: entries_of(&rows),
        })
    })();
    let changed = store.changed();
    store.close();
    let read = read.map_err(|e| format!("its store {path} cannot be read: {e}"))?;
    if changed {
        return Err(format!(
            "its store {path} changed while it was read without its WAL"
        ));
    }
    Ok(read)
}

pub(super) fn text_column(row: &Row, column: &str) -> Option<String> {
    match row.get(column) {
        Some(Sql::Text(t)) => Some(t.clone()),
        _ => None,
    }
}

pub(super) fn roots_of(rows: &[Row]) -> Vec<(String, String)> {
    let mut roots: Vec<(String, String)> = Vec::new();
    for row in rows {
        let (Some(id), Some(root)) = (text_column(row, "id"), text_column(row, "root")) else {
            continue;
        };
        match roots.iter_mut().find(|(k, _)| *k == id) {
            Some(slot) => slot.1 = root,
            None => roots.push((id, root)),
        }
    }
    roots
}

pub(super) fn entries_of(rows: &[Row]) -> Vec<(String, CommandHoldEntry)> {
    let mut entries = Vec::new();
    for row in rows {
        let (Some(key), Some(value)) = (text_column(row, "key"), text_column(row, "value")) else {
            continue;
        };
        let worktree_id = key[COMMAND_HOLD.len()..].to_owned();
        for entry in parse_command_holds(Some(&value)) {
            entries.push((worktree_id.clone(), entry));
        }
    }
    entries
}

/// `execMarks(places, now)`: the live external commands' marks, one per holder.
pub(super) fn exec_marks(places: &PsPlaces, now: f64) -> Vec<ExecMark> {
    let mut by_pid: Vec<ExecMark> = Vec::new();
    for dir in pool_dirs(places) {
        for mark in exec_marks_in(&dir, now) {
            if !by_pid.iter().any(|m| m.pid == mark.pid) {
                by_pid.push(mark);
            }
        }
    }
    by_pid
}
