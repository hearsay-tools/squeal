//! 032-436: a live root's per-worktree singleton (001 D10), the
//! `<common>/squeal/locks/<worktree id>.sqlite` exclusive lock every stable
//! daemon holds for life. A native owner holds it from before its journal
//! and remote leases until its teardown ends, so a stable probe in any clone
//! (`recordedDaemonLiveness`) reads this root as `unknown`, never `absent`,
//! and keeps its leases under the existing TTL. No heartbeat, row or other
//! metadata is written: the lock is the only signal, as in stable.
//!
//! File-descriptor lifetime: only SQLite opens the lock file in this
//! process, so its per-inode bookkeeping keeps the POSIX lock across
//! other connections' closes. Stat the path; never open it with `std::fs`.
use rusqlite::{Connection, ErrorCode, OpenFlags};
use rustix::process::geteuid;
use std::{
    fs::{self, DirBuilder},
    io,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

/// Probes (stable `lockFree`, the CLI's `store::free`, presence) hold the
/// lock for a moment; a holder past this window is a daemon.
pub(super) const WINDOW: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(10);

/// Held for the root's life. Dropping it ends the transaction and closes.
pub(super) struct RootLock(Option<Connection>);

impl Drop for RootLock {
    fn drop(&mut self) {
        if let Some(db) = self.0.take() {
            let _ = db.execute_batch("ROLLBACK");
            let _ = db.close();
        }
    }
}

/// `<common>/squeal/locks/<id>.sqlite`.
pub(super) fn path(common: &Path, id: &str) -> PathBuf {
    common.join("squeal/locks").join(format!("{id}.sqlite"))
}

/// Takes the lock, retrying a momentary holder for `window`. Fails closed:
/// `WouldBlock` when another process keeps it, `Interrupted` when `stopped`
/// says the registration ended while waiting, any other error for an
/// unsafe path or a failed open. Each attempt is a fresh connection, closed
/// on failure (001-153: a kept one holds SHARED or PENDING).
pub(super) fn acquire(
    common: &Path,
    id: &str,
    window: Duration,
    stopped: impl Fn() -> bool,
) -> io::Result<RootLock> {
    let file = path(common, id);
    directory(file.parent().unwrap())?;
    let end = Instant::now() + window;
    loop {
        if let Some(db) = attempt(&file)? {
            return Ok(RootLock(Some(db)));
        }
        if stopped() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        if Instant::now() >= end {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                format!("another daemon holds {}", file.display()),
            ));
        }
        thread::sleep(POLL);
    }
}

/// `locks/`: a private-owner directory, never a link. Created 0700.
fn directory(dir: &Path) -> io::Result<()> {
    if let Err(e) = DirBuilder::new().mode(0o700).create(dir)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(e);
    }
    let m = fs::symlink_metadata(dir)?;
    if !m.is_dir() || m.uid() != geteuid().as_raw() || m.mode() & 0o002 != 0 {
        return Err(unsafe_path(dir));
    }
    Ok(())
}

/// The lock and its sidecars: absent, or one private regular file each.
fn files(file: &Path) -> io::Result<()> {
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let mut name = file.as_os_str().to_owned();
        name.push(suffix);
        let path = Path::new(&name);
        match fs::symlink_metadata(path) {
            Ok(m) if m.is_file() && m.nlink() == 1 && m.uid() == geteuid().as_raw() => (),
            Ok(_) => return Err(unsafe_path(path)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn attempt(file: &Path) -> io::Result<Option<Connection>> {
    files(file)?;
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NOFOLLOW
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(file, flags).map_err(io::Error::other)?;
    let taken = db
        .busy_timeout(Duration::ZERO)
        .and_then(|()| db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE"));
    match taken {
        Ok(()) => {
            // Between the check and the open a same-user rename could swap it.
            files(file)?;
            Ok(Some(db))
        }
        Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => Ok(None),
        Err(e) => Err(io::Error::other(e)),
    }
}

fn unsafe_path(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!("unsafe daemon lock {}", path.display()),
    )
}

/// Stable takes this lock for a recovery, but not during ordinary use. Keep
/// every existing daemon lock too, including those of linked worktrees.
pub(crate) fn recovery_locks(common: &Path) -> io::Result<impl Drop> {
    let take = |id: &str| acquire(common, id, Duration::ZERO, || false);
    let mut held = vec![take("store-recovery")?];
    for entry in fs::read_dir(common.join("squeal/locks"))? {
        let name = entry?.file_name();
        if let Some(id) = name.to_str().and_then(|s| s.strip_suffix(".sqlite"))
            && id.len() == 16
            && id.bytes().all(|b| b.is_ascii_hexdigit())
        {
            held.push(take(id)?);
        }
    }
    Ok(held)
}

#[cfg(feature = "daemon-allocator")]
pub(crate) fn mark_lock(common: &Path) -> io::Result<impl Drop> {
    acquire(common, "store-recovery", Duration::ZERO, || false)
}
