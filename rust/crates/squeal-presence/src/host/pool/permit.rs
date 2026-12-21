//! Taking `pool.<i>.lock` permits as `takePermit` (`src/core/slow/slot.ts`) takes them, never
//! waiting: a held permit is `None`, any other failure an error.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags, params};

use super::{PoolDir, PoolError};

/// Who takes a permit, written to its `holder` row (`SlowSlotOwner`): the holding process and the
/// worktree id it serves (a worktree id, an exec command's worktree, or `runner-host:<root>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner {
    pub pid: u32,
    pub worktree_id: String,
}

/// `poolPermitFile(i)`: permit `i` of the pool. The slow slot's files are its own.
pub fn permit_file(index: usize) -> String {
    format!("pool.{index}.lock")
}

/// `takePermit(path, owner)`: permit `path`'s exclusive lock, kept by the returned connection
/// until it closes; `Ok(None)` when another connection holds it (`SQLITE_BUSY` or
/// `SQLITE_LOCKED`, in this process or another). Opens read-write, created when missing, with
/// `SQLITE_OPEN_NOFOLLOW` (a link anywhere in the path is an error, not a permit); sets no busy
/// timeout; `PRAGMA locking_mode = EXCLUSIVE`, `BEGIN EXCLUSIVE`; replaces the `holder` row with
/// `(pid, worktree_id, now())`; `COMMIT`. In exclusive locking mode the committed connection
/// keeps its lock, so the row is on disk while the permit is held. Any error after the lock was
/// taken closes the connection and so returns the permit. `now` is the wall clock in epoch
/// milliseconds (`Date.now()`), read once the lock is taken, as TypeScript reads it.
pub fn take_permit(
    path: &Path,
    owner: &Owner,
    now: &dyn Fn() -> i64,
) -> rusqlite::Result<Option<Connection>> {
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(Duration::ZERO)?;
    if let Err(e) = db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE") {
        return match e.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Ok(None),
            _ => Err(e),
        };
    }
    db.execute_batch("CREATE TABLE IF NOT EXISTS holder(pid INTEGER NOT NULL, worktree_id TEXT NOT NULL, since INTEGER NOT NULL); DELETE FROM holder")?;
    db.execute(
        "INSERT INTO holder(pid,worktree_id,since) VALUES (?,?,?)",
        params![owner.pid, owner.worktree_id, now()],
    )?;
    db.execute_batch("COMMIT")?;
    Ok(Some(db))
}

/// One held permit of the pool: permit `index`'s connection. Dropping it, or [`Permit::release`],
/// closes the connection and returns the permit at once.
pub struct Permit {
    index: usize,
    path: PathBuf,
    conn: Connection,
}

impl Permit {
    /// The `i` of its `pool.<i>.lock`.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Its lock file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Closes the connection, returning the permit (`db.close()`). Idempotent by ownership.
    pub fn release(self) {
        drop(self.conn);
    }
}

impl fmt::Debug for Permit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Permit")
            .field("index", &self.index)
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl PoolDir {
    /// Permit `index` for `owner`, or `None` while it is held.
    pub fn take(
        &self,
        index: usize,
        owner: &Owner,
        now: &dyn Fn() -> i64,
    ) -> Result<Option<Permit>, PoolError> {
        let path = self.path().join(permit_file(index));
        match take_permit(&path, owner, now) {
            Ok(Some(conn)) => Ok(Some(Permit { index, path, conn })),
            Ok(None) => Ok(None),
            Err(error) => Err(PoolError::Sqlite { path, error }),
        }
    }

    /// The raw take of `#take`: tries `pool.0.lock` upward, lowest index first, and stops at
    /// `count` held or after `slots` permits. Returns what it holds, in index order, possibly
    /// fewer than `count` (the rest are held elsewhere).
    ///
    /// The caller passes the permits it seeks plus those it reserves for older waiters (at most
    /// `slots`), and itself keeps what the policy allows and closes the excess at once (drop
    /// the [`Permit`]s); TypeScript counts what is free that way, then returns the excess.
    ///
    /// On any failure but busy, every permit this call took is closed before the error returns,
    /// as `#take` closes them before it rethrows; permits held from earlier calls are untouched.
    pub fn take_up_to(
        &self,
        slots: usize,
        count: usize,
        owner: &Owner,
        now: &dyn Fn() -> i64,
    ) -> Result<Vec<Permit>, PoolError> {
        let mut held = Vec::new();
        let mut index = 0;
        while index < slots && held.len() < count {
            // An error drops `held`, closing each connection it took.
            if let Some(permit) = self.take(index, owner, now)? {
                held.push(permit);
            }
            index += 1;
        }
        Ok(held)
    }
}
