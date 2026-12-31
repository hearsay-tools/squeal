//! The read `squeal ps` takes of a daemon's store (`openReadOnly` and `changed` in
//! `src/core/ps/work.ts`): one read-only connection that creates no file.
//!
//! SQLite's WAL reader creates `-wal` and `-shm` when they are missing, so a store that has
//! both is opened plain read-only, and any other is opened `immutable`, which opens no other
//! file: without a `-wal`, or with an empty one, every commit is in the database file. Such a
//! read records the file's state, and [`ReadOnlyStore::changed`] tells whether a writer
//! checkpointed into it during the read. A `-wal` with frames and no `-shm`, as a crash leaves
//! it, may hold commits only a reader that creates `-shm` recovers: that store is refused. The
//! limit TypeScript names stays: the last connection can close, and remove both files, between
//! the check and the first read, and the reader then makes them again. [`read`](crate::read)
//! and its tests are untouched by this path.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

/// The schema whose tables a reader knows (`READS_SCHEMA`); a later one adds to them.
const READS_SCHEMA: f64 = 1.0;

/// Why a store was not opened, each as `openReadOnly`'s text names it.
#[derive(Debug, Clone, PartialEq)]
pub enum ReadOnlyRefusal {
    /// A `-wal` with frames and no `-shm`.
    WalWithoutShm,
    /// A `user_version` below 1: no tables yet.
    Schema(f64),
    /// The stat or the open failed: the message of the error Node throws (`error.message`).
    Unreadable(String),
}

/// One store opened read-only (`openReadOnly`'s `{ db, file }`).
pub struct ReadOnlyStore {
    conn: Connection,
    path: PathBuf,
    /// The file's state for an `immutable` read; `None` for a read beside a live WAL.
    file: Option<FileState>,
}

/// The fields `changed` compares: `ino`, `size`, `mtimeNs`, `ctimeNs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileState {
    ino: u64,
    size: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}

fn state_of(path: &Path) -> io::Result<FileState> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::metadata(path)?;
    Ok(FileState {
        ino: meta.ino(),
        size: meta.size(),
        mtime: (meta.mtime(), meta.mtime_nsec()),
        ctime: (meta.ctime(), meta.ctime_nsec()),
    })
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// `openReadOnly(path)` with its busy timeout: the connection, or why there is none.
pub fn open_read_only(path: &Path, busy_timeout_ms: u32) -> Result<ReadOnlyStore, ReadOnlyRefusal> {
    let unreadable = |e: &io::Error, syscall: &str, at: &Path| {
        ReadOnlyRefusal::Unreadable(node_message(e, syscall, at))
    };
    let file = state_of(path).map_err(|e| unreadable(&e, "stat", path))?;
    let wal_path = sibling(path, "-wal");
    let wal = match fs::metadata(&wal_path) {
        Ok(meta) => Some(meta.len()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(unreadable(&e, "stat", &wal_path)),
    };
    let held = wal.is_some() && sibling(path, "-shm").exists();
    if !held && wal.unwrap_or(0) > 0 {
        return Err(ReadOnlyRefusal::WalWithoutShm);
    }
    let sqlite = |e: rusqlite::Error| ReadOnlyRefusal::Unreadable(sqlite_message(&e));
    let conn = if held {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        Connection::open_with_flags(path, flags)
    } else {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_URI;
        Connection::open_with_flags(immutable_uri(path), flags)
    }
    .map_err(sqlite)?;
    conn.execute_batch(&format!("PRAGMA busy_timeout = {busy_timeout_ms}"))
        .map_err(sqlite)?;
    let version: f64 = conn
        .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
        .map_err(sqlite)? as f64;
    if version >= READS_SCHEMA {
        crate::withdrawn::hide(&conn, false).map_err(sqlite)?;
        return Ok(ReadOnlyStore {
            conn,
            path: path.to_owned(),
            file: (!held).then_some(file),
        });
    }
    Err(ReadOnlyRefusal::Schema(version))
}

impl ReadOnlyStore {
    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    /// `file !== null && changed(path, file)`: a writer opened the store and checkpointed into
    /// its file during an `immutable` read, or it is gone; always `false` beside a live WAL.
    pub fn changed(&self) -> bool {
        match self.file {
            None => false,
            Some(before) => state_of(&self.path).map_or(true, |after| after != before),
        }
    }

    /// `db.close()`.
    pub fn close(self) {
        let _ = self.conn.close();
    }
}

/// `immutableUrl(path)`: `file:` and the path, every byte but the unreserved ones and `/`
/// percent-encoded, then `?immutable=1`. SQLite decodes it to the same path `pathToFileURL`
/// gives.
fn immutable_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file:");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            uri.push(b as char);
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    uri.push_str("?immutable=1");
    uri
}

/// `error.message` of a `node:sqlite` error: SQLite's own message.
fn sqlite_message(error: &rusqlite::Error) -> String {
    match error {
        rusqlite::Error::SqliteFailure(_, Some(message)) => message.clone(),
        rusqlite::Error::SqliteFailure(failure, None) => {
            rusqlite::ffi::code_to_str(failure.extended_code.get()).to_owned()
        }
        other => other.to_string(),
    }
}

/// `error.message` of the error `fs.statSync` throws: `<CODE>: <libuv message>, <syscall>
/// '<path>'`.
pub fn node_message(error: &io::Error, syscall: &str, path: &Path) -> String {
    let n = error.raw_os_error().unwrap_or(0);
    let (code, message) = match n {
        1 => ("EPERM", "operation not permitted"),
        2 => ("ENOENT", "no such file or directory"),
        5 => ("EIO", "i/o error"),
        13 => ("EACCES", "permission denied"),
        20 => ("ENOTDIR", "not a directory"),
        21 => ("EISDIR", "illegal operation on a directory"),
        36 if cfg!(target_os = "linux") => ("ENAMETOOLONG", "name too long"),
        40 if cfg!(target_os = "linux") => ("ELOOP", "too many symbolic links encountered"),
        62 if cfg!(target_os = "macos") => ("ELOOP", "too many symbolic links encountered"),
        63 if cfg!(target_os = "macos") => ("ENAMETOOLONG", "name too long"),
        _ => return format!("Unknown system error -{n}, {syscall} '{}'", path.display()),
    };
    format!("{code}: {message}, {syscall} '{}'", path.display())
}
