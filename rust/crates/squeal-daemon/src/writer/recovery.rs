//! 032-1124. Only an explicit start or the clone owner, before opening any
//! writers. Never a status read, scratch fixture, or error in a live writer.
mod rotate;

use crate::{launch::ServerGuard, registration::recovery_locks, scratch::Scratch};
use rusqlite::{Connection, ErrorCode, OpenFlags};
use squeal_store::StoreKind;
use std::{
    fs,
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
    time::Duration,
};

struct Fault {
    reason: String,
    found: &'static str,
    at: i64,
}

impl Fault {
    fn open(reason: String) -> Self {
        Self {
            reason,
            found: "start",
            at: 0,
        }
    }
}

/// `start` reads the main store before even trying to start a daemon (the
/// stop mark). Nothing else in this process may hold a store connection.
pub fn before_start(root: &Path) -> io::Result<()> {
    // Leave missing and unsafe paths to the ordinary start diagnostics. Never
    // create the native layout during a healthy handoff to a stable daemon.
    let Ok(path) = Scratch::existing_main(root) else {
        return Ok(());
    };
    if fault(&path, StoreKind::Main).is_none() {
        return Ok(());
    }
    let layout = Scratch::ensure_live(root)?;
    let guard = ServerGuard::acquire(&layout).map_err(|e| {
        io::Error::other(format!("could not recover damaged store: clone lock: {e}"))
    })?;
    recover(&layout, root, &guard)?;
    Ok(())
}

/// The daemon also starts on its own, without the `start` command.
#[cfg(feature = "daemon-allocator")]
pub(crate) fn on_launch(layout: Scratch, root: &Path, guard: &ServerGuard) -> io::Result<Scratch> {
    if layout.is_live() && suspect(&layout)? {
        return recover(&layout, root, guard);
    }
    Ok(layout)
}

#[cfg(feature = "daemon-allocator")]
fn suspect(layout: &Scratch) -> io::Result<bool> {
    for kind in StoreKind::ALL {
        let path = layout.database(kind)?;
        if fault(&path, kind).is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn recover(layout: &Scratch, root: &Path, _owner: &ServerGuard) -> io::Result<Scratch> {
    let _locks = recovery_locks(layout.common_dir()).map_err(|e| {
        io::Error::other(format!("could not lock the clone for store recovery: {e}"))
    })?;
    // Check access to *all* the damaged files before replacing the first.
    let mut held = Vec::new();
    for kind in StoreKind::ALL {
        let path = layout.database(kind)?;
        // Recheck under the same lock as stable. A competing start may have
        // replaced the store since the first look. Never follow it by path.
        if let Some(problem) = fault(&path, kind) {
            let lock = rotate::lock(layout, kind).map_err(|e| {
                io::Error::other(format!(
                    "could not lock {} for recovery: {e}",
                    path.display()
                ))
            })?;
            held.push((kind, problem, lock));
        }
    }
    let mut current = layout.clone();
    for (kind, problem, lock) in held {
        rotate::replace(&current, kind, &problem, &lock).map_err(|e| {
            io::Error::other(format!("could not recover {}: {e}", kind.file_name()))
        })?;
        current = Scratch::open_live(root)?;
    }
    Ok(current)
}

fn fault(path: &Path, kind: StoreKind) -> Option<Fault> {
    match fs::symlink_metadata(path).ok()?.len() {
        0 => return None,
        // No SQLite page can fit. Even a read-only SQLite handle could
        // otherwise rewrite the shared memory of a damaged WAL.
        1..512 => return Some(Fault::open("truncated database header page".into())),
        _ => (),
    }
    match probe(path) {
        Ok(1) if kind == StoreKind::Main => marked(path),
        Err(err)
            if matches!(
                err.sqlite_error_code(),
                Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
            ) =>
        {
            Some(Fault::open(err.to_string()))
        }
        _ => None,
    }
}

// A current stable daemon marks the exact file it found damaged. Do not
// condemn an unrelated replacement on a stale or incomplete mark.
fn marked(path: &Path) -> Option<Fault> {
    let mark = path.with_extension("sqlite.check-failed");
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(mark)
        .ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file()
        || metadata.nlink() != 1
        || metadata.uid() != rustix::process::geteuid().as_raw()
    {
        return None;
    }
    let mut raw = String::new();
    file.take(64 * 1024).read_to_string(&mut raw).ok()?;
    let value = squeal_json::parse(&raw).ok()?;
    let current = fs::symlink_metadata(path).ok()?;
    let named = &value["file"];
    if named["dev"].as_i64()? != i64::try_from(current.dev()).ok()?
        || named["ino"].as_i64()? != i64::try_from(current.ino()).ok()?
    {
        return None;
    }
    let found = match value["found"].as_str()? {
        "full-check" => "full-check",
        "daemon" => "daemon",
        "hook" => "hook",
        _ => return None,
    };
    Some(Fault {
        reason: value["problem"].as_str()?.to_owned(),
        at: value["at"].as_i64()?,
        found,
    })
}

// Read-only: even on a failed open, closing must not checkpoint a WAL away.
// A busy store, missing object, future schema etc. goes to the ordinary open.
fn probe(path: &Path) -> rusqlite::Result<i64> {
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(Duration::ZERO)?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version == 1 {
        db.query_row("SELECT count(*) FROM sqlite_schema", [], |_| Ok(()))?;
        db.query_row(
            "SELECT (SELECT value FROM meta ORDER BY key LIMIT 1)",
            [],
            |_| Ok(()),
        )?;
    }
    Ok(version)
}

/// Stable and native daemons both honour this mark. Only the next owner
/// may replace the file. The check used this layout, not just this path.
#[cfg(feature = "daemon-allocator")]
pub(crate) fn mark(layout: &Scratch, at: i64, problem: &str) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    use squeal_json::{object, to_string};
    use std::io::Write;
    let _guard = crate::registration::mark_lock(layout.common_dir())?;
    let path = layout.database(StoreKind::Main)?;
    if marked(&path).is_some() {
        return Ok(());
    }
    let meta = fs::symlink_metadata(&path)?;
    let file = object! {"dev" => meta.dev() as i64, "ino" => meta.ino() as i64};
    let note = object! {"at" => at, "file" => file, "found" => "full-check", "problem" => problem};
    let mark = path.with_extension("sqlite.check-failed");
    let temp = path.with_extension(format!("sqlite.check-{}", crate::primitives::random_hex()?));
    let mut out = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temp)?;
    out.write_all(to_string(&note).as_bytes())?;
    out.sync_all()?;
    layout.database(StoreKind::Main)?;
    // Preserve an old mark for another inode. No reader of it may see a
    // partial document, even across a crash.
    match renameat_with(CWD, &temp, CWD, &mark, RenameFlags::NOREPLACE) {
        Err(rustix::io::Errno::EXIST) => {
            let old = fs::symlink_metadata(&mark)?;
            if !old.is_file()
                || old.nlink() != 1
                || old.uid() != rustix::process::geteuid().as_raw()
            {
                return Err(io::Error::other("unsafe store mark"));
            }
            renameat_with(CWD, temp, CWD, mark, RenameFlags::EXCHANGE)?;
        }
        result => result?,
    }
    Ok(())
}
