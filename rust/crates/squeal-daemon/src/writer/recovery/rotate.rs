//! Recovery never unlinks a store. Build a complete replacement on the same
//! filesystem first. Exchange it last, with the old inode still locked.
use crate::scratch::Scratch;
use rusqlite::{Connection, OpenFlags};
use rustix::fs::{CWD, FlockOperation, RenameFlags, fcntl_lock, renameat_with};
use squeal_json::{object, to_string};
use squeal_store::StoreKind;
use std::{
    fs::{File, OpenOptions},
    io,
    os::unix::fs::{FileExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn name(path: &Path, suffix: &str) -> PathBuf {
    let mut full = path.as_os_str().to_owned();
    full.push(suffix);
    full.into()
}

pub(super) fn lock(layout: &Scratch, kind: StoreKind) -> io::Result<File> {
    let path = layout.database(kind)?;
    // Not BEGIN EXCLUSIVE: that permits other WAL readers. Every SQLite
    // connection in this process must be closed first. Do not open or close
    // another descriptor for this inode until the exchange is complete.
    let held = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(&path)?;
    fcntl_lock(&held, FlockOperation::NonBlockingLockExclusive)
        .map_err(|e| io::Error::other(format!("cannot lock damaged database: {e}")))?;
    layout.database(kind)?;
    supported(&held)?;
    Ok(held)
}

pub(super) fn replace(
    layout: &Scratch,
    kind: StoreKind,
    fault: &super::Fault,
    _held: &File,
) -> io::Result<()> {
    let path = layout.database(kind)?;
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_millis() as i64;
    let save = name(
        &path,
        &format!(".corrupt-{at}-{}", crate::primitives::random_hex()?),
    );
    let mut note = object! {"at" => at, "movedTo" => save.to_string_lossy().as_ref(), "reason" => fault.reason.as_str(), "found" => fault.found};
    if let squeal_json::Value::Object(fields) = &mut note {
        if fault.found == "full-check" {
            fields.insert("checkedAt", fault.at);
            fields.insert("check", "full");
        } else if fault.at > 0 {
            fields.insert("markedAt", fault.at);
        }
    }
    let note = to_string(&note);
    // SQLite can fail after creating sidecars. Keep only this attempt's new
    // files in the private folder. No old inode ever enters its cleanup.
    let stage = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir_in(path.parent().unwrap())?;
    let new = stage.path().join(kind.file_name());
    fresh(&new, kind, &note).map_err(|e| {
        io::Error::other(format!("replacement failed, original left in place: {e}"))
    })?;
    layout.database(kind)?;
    renameat_with(CWD, &new, CWD, &save, RenameFlags::NOREPLACE)?;
    let mut moved = vec![(new, save.clone())];
    let mut publish = || -> io::Result<()> {
        for suffix in ["-journal", "-shm", "-wal", ".check-failed"] {
            if suffix == ".check-failed" && fault.found == "start" {
                continue;
            }
            let from = name(&path, suffix);
            let to = name(&save, suffix);
            match renameat_with(CWD, &from, CWD, &to, RenameFlags::NOREPLACE) {
                Ok(()) => moved.push((from, to)),
                Err(rustix::io::Errno::NOENT) => (),
                Err(e) => return Err(e.into()),
            }
        }
        renameat_with(CWD, &save, CWD, &path, RenameFlags::EXCHANGE)?;
        Ok(())
    };
    if let Err(e) = publish() {
        for (from, to) in moved.into_iter().rev() {
            renameat_with(CWD, to, CWD, from, RenameFlags::NOREPLACE)?;
        }
        return Err(e);
    }
    if kind != StoreKind::Main {
        eprintln!(
            "{} was corrupt and moved to {}; rebuilding",
            kind.file_name(),
            save.display()
        );
    }
    Ok(())
}

/// A future SQLite file format itself can give NOTADB, even before a
/// user_version can be read through SQL.
fn supported(held: &File) -> io::Result<()> {
    let mut header = [0; 72];
    let n = held.read_at(&mut header, 0)?;
    if header.starts_with(b"SQLite format 3\0")
        && ((n >= 20 && (header[18] > 2 || header[19] > 2))
            || (n >= 64 && u32::from_be_bytes(header[60..64].try_into().unwrap()) > 1))
    {
        return Err(io::Error::other("unsupported database format or version"));
    }
    Ok(())
}

fn fresh(path: &Path, kind: StoreKind, note: &str) -> io::Result<()> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(io::Error::other)?;
    db.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; PRAGMA journal_mode=WAL; BEGIN IMMEDIATE")
        .map_err(io::Error::other)?;
    db.execute_batch(super::super::database::section(kind))
        .map_err(io::Error::other)?;
    db.execute(
        "INSERT INTO meta(key,value) VALUES ('store.recovered',?)",
        [note],
    )
    .map_err(io::Error::other)?;
    db.execute_batch("COMMIT").map_err(io::Error::other)?;
    // A successful WAL commit is not enough. Closing the last connection
    // does not report a failed automatic checkpoint (e.g. disk full).
    let checkpoint: (i64, i64, i64) = db
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .map_err(io::Error::other)?;
    if checkpoint != (0, 0, 0) {
        return Err(io::Error::other("replacement WAL not fully checkpointed"));
    }
    db.close().map_err(|(_, e)| io::Error::other(e))?;
    file.sync_all()
}
