//! The per-user capacity pool's files (spec 011 C10, 021 D18, 030 D5; row 032-360): the private
//! directory, the `pool.<i>.lock` permits and the `pool.mark.*` demand marks, in TypeScript
//! 0.1.812's exact formats (`src/core/capacity/{pool,marks}.ts`, `src/core/slow/slot.ts`), so a
//! Rust holder and a TypeScript holder share one pool.
//!
//! The file layer only. No admission policy (row 032-359 owns it), no CPU reading, no timer and
//! no daemon wiring: a caller chooses how many permits to seek and when to publish.
//!
//! # Ownership
//!
//! A permit is held by an open SQLite connection in exclusive locking mode ([`Permit`]); the OS
//! drops the lock when the process dies, however it dies, and no pid is read back. Two rules
//! keep that lock while the process lives:
//!
//! - **Never open a permit file outside SQLite.** POSIX `fcntl` locks belong to the process and
//!   inode, and closing *any* descriptor of that inode drops them all. SQLite's unix VFS shares
//!   one lock table per inode across this process's connections and defers such closes, so
//!   another SQLite connection (a second [`take_permit`], [`super::read_record`]'s `immutable`
//!   read, [`super::held_permits`]) is safe, and a raw `std::fs::File::open` then drop is not.
//! - **Every raw open in this module is of a file that cannot be a live permit.** A mark is
//!   written to its fixed `<mark>.tmp` only after unlinking that name and creating it again with
//!   `O_CREAT | O_EXCL | O_NOFOLLOW`, so a planted link (symbolic or hard) to a permit is removed,
//!   never opened or truncated. A peer's mark is opened only when `lstat` shows a regular file
//!   with one link, and is dropped unread when `fstat` on the opened descriptor disagrees.
//!
//! Residual limits: an actor with this user's uid that swaps a mark's name for a hard link to a
//! live permit between the `lstat` and the `open` of [`read_marks`] makes that open and close
//! drop this process's lock on that permit. The directory is private (mode 0700, this uid), so
//! only a process that could already kill the holder can do it.
//!
//! # Clocks
//!
//! Every time here is the wall clock in epoch milliseconds, as TypeScript's `Date.now()` and
//! `mtimeMs`: a holder's `since`, a mark's `since` and a mark's freshness. Callers pass it in;
//! a monotonic clock must never reach a mark or a holder row.

mod dir;
mod mark;
mod permit;

use std::fmt;
use std::path::PathBuf;

pub use dir::{PoolDir, repairable};
pub use mark::{
    ExecMark, MARK_FRESH_MS, MARK_PREFIX, PoolMark, ProjectCap, clear_mark, mark_file, read_marks,
    write_mark,
};
pub use permit::{Owner, Permit, permit_file, take_permit};

/// Why a pool operation failed. A permit another process holds is not a failure: it is `None`
/// from [`take_permit`] and a shorter list from [`PoolDir::take_up_to`].
#[derive(Debug)]
pub enum PoolError {
    /// The directory is not this user's private directory (`checkPrivateDir`'s refusals).
    Refused(String),
    /// A file system call on `path` failed.
    Io {
        path: PathBuf,
        error: std::io::Error,
    },
    /// SQLite failed on permit `path` with anything but busy or locked: the file is no
    /// database, a link, a directory, unreadable, or the disk failed.
    Sqlite {
        path: PathBuf,
        error: rusqlite::Error,
    },
}

impl fmt::Display for PoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PoolError::Refused(text) => f.write_str(text),
            PoolError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            PoolError::Sqlite { path, error } => {
                write!(f, "capacity permit {}: {error}", path.display())
            }
        }
    }
}

impl std::error::Error for PoolError {}
