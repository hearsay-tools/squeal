//! The only path to a SQLite handle. Live V1 writers complete lazy D5 objects.
use crate::{
    scratch::Scratch,
    took::{Part, part},
};
use rusqlite::{Connection, ErrorCode, OpenFlags, Transaction, TransactionBehavior, ffi};
use sha2::{Digest, Sha256};
use squeal_store::StoreKind;
use std::{
    io,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

const SCHEMA: &str = include_str!("../../../../../test/contracts/store/schema.sql");

fn section(kind: StoreKind) -> &'static str {
    SCHEMA
        .split("\n-- database: ")
        .skip(1)
        .filter_map(|s| s.split_once('\n'))
        .find(|(name, _)| *name == kind.file_name())
        .expect("missing D5 store")
        .1
}

// TS v1 stopped creating these objects but left them in existing stores.
// Exclude only the exact rows from the live fingerprint; preserve them on
// disk for rollback.
const RETIRED_LOADED_MODULES_SQL: &[u8] = b"CREATE TABLE loaded_modules (
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  recorded_at INTEGER NOT NULL,
  modules TEXT NOT NULL,
  PRIMARY KEY (project, path, key)
) STRICT, WITHOUT ROWID";
const RETIRED_STATES_BY_BLOB_SQL: &[u8] = b"CREATE INDEX states_by_blob ON states (blob)";

// Include automatic indexes and triggers, not just versioned table names.
fn fingerprint(db: &Connection, kind: StoreKind, live: bool) -> rusqlite::Result<[u8; 32]> {
    let mut hash = Sha256::new();
    let mut stmt = db.prepare(
        "SELECT type, name, tbl_name, coalesce(sql,'') FROM sqlite_schema ORDER BY type, name",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let object = row.get_ref(0)?.as_bytes()?;
        let name = row.get_ref(1)?.as_bytes()?;
        let table = row.get_ref(2)?.as_bytes()?;
        let mut sql = row.get_ref(3)?.as_bytes()?;
        let normalized;
        if live {
            match (kind, object, name, table) {
                (StoreKind::Main, b"table", b"loaded_modules", b"loaded_modules")
                    if sql == RETIRED_LOADED_MODULES_SQL =>
                {
                    continue;
                }
                (StoreKind::Code, b"index", b"states_by_blob", b"states")
                    if sql == RETIRED_STATES_BY_BLOB_SQL =>
                {
                    continue;
                }
                // Older V1 releases appended a nullable runner to either or both tables.
                (StoreKind::Main, b"table", b"checks", b"checks")
                    if sql.starts_with(b"CREATE TABLE checks (") =>
                {
                    normalized = String::from_utf8_lossy(sql).replacen(
                        "first_seen_at INTEGER NOT NULL, runner TEXT,\n",
                        "first_seen_at INTEGER NOT NULL,\n",
                        1,
                    );
                    sql = normalized.as_bytes();
                }
                (StoreKind::Main, b"table", b"results", b"results")
                    if sql.starts_with(b"CREATE TABLE results (") =>
                {
                    normalized = String::from_utf8_lossy(sql).replacen(
                        "last_used_at INTEGER NOT NULL, runner TEXT,\n",
                        "last_used_at INTEGER NOT NULL,\n",
                        1,
                    );
                    sql = normalized.as_bytes();
                }
                _ => {}
            }
        }
        for bytes in [object, name, table, sql] {
            hash.update(bytes.len().to_le_bytes());
            hash.update(bytes);
        }
    }
    Ok(hash.finalize().into())
}

pub(super) struct Database {
    pub scratch: Scratch,
    pub kind: StoreKind,
    expected: [u8; 32],
}

// Only the embedded D5 reference is immutable. Serialize initialization per
// kind, leaving failed opens retryable. Never memoize a scratch observation.
fn expected(kind: StoreKind) -> rusqlite::Result<[u8; 32]> {
    static REFERENCES: [Mutex<Option<[u8; 32]>>; StoreKind::ALL.len()] =
        [const { Mutex::new(None) }; StoreKind::ALL.len()];
    let mut slot = REFERENCES[kind as usize].lock().expect("schema reference");
    if let Some(sum) = *slot {
        return Ok(sum);
    }
    let reference = Connection::open_in_memory()?;
    reference.execute_batch(section(kind))?;
    let sum = fingerprint(&reference, kind, false)?;
    *slot = Some(sum);
    Ok(sum)
}

fn complete_lazy(tx: &Transaction<'_>, kind: StoreKind) -> rusqlite::Result<()> {
    // schema-dump.ts guarantees blank lines delimit statements, even triggers.
    for statement in section(kind).split("\n\n").map(str::trim) {
        let mut words = statement.split_whitespace();
        let (Some("CREATE"), Some(object), Some(name)) = (words.next(), words.next(), words.next())
        else {
            continue;
        };
        let lazy = match kind {
            StoreKind::Main => matches!(
                name,
                "environment_walks"
                    | "environments"
                    | "import_exported_files"
                    | "import_files"
                    | "import_identities"
                    | "import_rekeys"
                    | "imports"
                    | "request_covered_files"
                    | "state_born"
                    | "test_file_closure_paths"
                    | "test_file_imports"
                    | "test_file_list_package_views"
                    | "test_file_list_walks"
                    | "test_file_own_walks"
                    | "worktree_environment_hashes"
                    | "worktree_listing_views"
            ),
            StoreKind::Code => name == "coverage_parts",
            StoreKind::Lint => false,
        };
        if lazy || matches!(object, "INDEX" | "TRIGGER") {
            tx.execute_batch(&statement.replacen(name, &format!("IF NOT EXISTS {name}"), 1))?;
        }
    }
    Ok(())
}

/// Another connection holds the lock that this one needs.
pub(crate) fn busy(e: &io::Error) -> bool {
    let sqlite = e.get_ref().and_then(|e| e.downcast_ref());
    matches!(
        sqlite.and_then(rusqlite::Error::sqlite_error_code),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    )
}

impl Database {
    pub fn new(scratch: &Scratch, kind: StoreKind) -> io::Result<Self> {
        Ok(Self {
            scratch: scratch.clone(),
            kind,
            expected: expected(kind).map_err(io::Error::other)?,
        })
    }

    pub fn connect(&self, flags: OpenFlags) -> io::Result<Connection> {
        let path = self.scratch.database(self.kind)?;
        // `Connection` is not `Sync`. SQLite's own mutex, taken for every cell,
        // was a third of a hook's CPU time with 46,000 checks (032-549).
        let own = OpenFlags::SQLITE_OPEN_NOFOLLOW | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let db = Connection::open_with_flags(path, flags | own).map_err(io::Error::other)?;
        db.busy_timeout(Duration::ZERO).map_err(io::Error::other)?;
        db.execute_batch("PRAGMA foreign_keys=ON")
            .map_err(io::Error::other)?;
        Ok(db)
    }

    fn unmade(&self, db: &Connection) -> io::Result<bool> {
        squeal_store::unmade(db, &self.scratch.database(self.kind)?)
    }

    /// Two syncs in place of eight real ones (032-703): on a slow disk three
    /// stores took longer than a hook waits. False: another process was first.
    fn make(&self, db: &mut Connection) -> io::Result<bool> {
        // One safe write of the first page: no version, no table, WAL. That is
        // the mark of an unmade store. The file format must be set before it,
        // and the rollback keeps `auto_vacuum` from writing a page of its own.
        db.execute_batch(
            "PRAGMA synchronous=NORMAL; BEGIN; PRAGMA auto_vacuum=INCREMENTAL; ROLLBACK;
             PRAGMA journal_mode=WAL; PRAGMA synchronous=OFF;",
        )
        .map_err(io::Error::other)?;
        // Tables and version are one commit in the write-ahead log. Its checksums
        // take it whole or not at all, so it needs no sync: a loss of power
        // leaves the mark. The file gets more only from a checkpoint, which syncs.
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(io::Error::other)?;
        let new = self.unmade(&tx)?;
        if new {
            tx.execute_batch(section(self.kind))
                .map_err(io::Error::other)?;
            self.validate(&tx)?;
        }
        tx.commit().map_err(io::Error::other)?;
        // Nothing of an existing store may be written without it.
        db.execute_batch("PRAGMA synchronous=NORMAL")
            .map_err(io::Error::other)?;
        Ok(new)
    }

    pub fn writer(&self, initialize: bool) -> io::Result<Connection> {
        let mut db = self.connect(OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        if db
            .is_readonly(rusqlite::MAIN_DB)
            .map_err(io::Error::other)?
        {
            return Err(io::Error::other("read-only scratch writer"));
        }
        if initialize && self.unmade(&db)? && self.make(&mut db)? {
            // Validated with the tables.
        } else if initialize && self.scratch.is_live() {
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(io::Error::other)?;
            // V1 TypeScript creates these on demand. Only execute embedded
            // contract DDL, never pragmas or SQL obtained from the file. The
            // complete fingerprint must match before any change commits.
            if fingerprint(&tx, self.kind, true).map_err(io::Error::other)? != self.expected {
                complete_lazy(&tx, self.kind).map_err(io::Error::other)?;
            }
            self.validate(&tx)?;
            if self.kind == StoreKind::Main {
                crate::consumers::retire_legacy_consumers(&tx).map_err(io::Error::other)?;
            }
            tx.commit().map_err(io::Error::other)?;
        } else {
            let tx = db.transaction().map_err(io::Error::other)?;
            self.validate(&tx)?;
            tx.commit().map_err(io::Error::other)?;
        }
        db.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA journal_size_limit=67108864;")
            .map_err(io::Error::other)?;
        Ok(db)
    }

    pub fn validate(&self, db: &Connection) -> io::Result<()> {
        let valid: bool = db
            .query_row(
                "SELECT user_version=1 AND application_id=0 AND auto_vacuum=2 AND encoding='UTF-8'
             AND page_size=4096 AND journal_mode='wal' AND foreign_keys=1
             FROM pragma_user_version, pragma_application_id, pragma_auto_vacuum, pragma_encoding,
                  pragma_page_size, pragma_journal_mode, pragma_foreign_keys",
                [],
                |r| r.get(0),
            )
            .map_err(io::Error::other)?;
        if !valid
            || fingerprint(db, self.kind, self.scratch.is_live()).map_err(io::Error::other)?
                != self.expected
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{}: incompatible scratch schema, version or pragmas",
                    self.kind.file_name()
                ),
            ));
        }
        Ok(())
    }
}

/// One short read-only transaction. Validation pins the read view before `read`.
/// Return owned evidence; never wait for an engine or another writer in `read`.
pub fn snapshot<T>(
    scratch: &Scratch,
    kind: StoreKind,
    read: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
) -> io::Result<T> {
    part(Part::Reads, || {
        snapshot_with(scratch, kind, None, None, read)
    })
}

/// Like `snapshot`, but it ends with `Interrupted` soon after `halt` holds.
pub fn snapshot_unless<T>(
    scratch: &Scratch,
    kind: StoreKind,
    halt: impl Fn() -> bool + Send + 'static,
    read: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
) -> io::Result<T> {
    let found = part(Part::Reads, || {
        snapshot_with(scratch, kind, None, Some(Box::new(halt)), read)
    });
    found.map_err(|e| match sqlite(&e) {
        Some(ffi::SQLITE_INTERRUPT) => io::ErrorKind::Interrupted.into(),
        _ => e,
    })
}

/// Like `snapshot`, but allow a fresh attempt during WAL-index recovery.
/// `deadline` bounds admission to `read`, not the callback or COMMIT.
pub fn snapshot_until<T>(
    scratch: &Scratch,
    kind: StoreKind,
    deadline: Instant,
    read: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
) -> io::Result<T> {
    part(Part::Reads, || {
        snapshot_with(scratch, kind, Some(deadline), None, read)
    })
}

/// What SQLite does for the snapshots of one thread, in hundreds of its steps.
#[cfg(test)]
pub(crate) mod steps {
    use std::cell::Cell;
    thread_local!(static STEPS: Cell<u64> = const { Cell::new(0) });

    pub fn count(db: &mut rusqlite::Connection) {
        let step = || {
            STEPS.set(STEPS.get() + 1);
            false
        };
        db.progress_handler(100, Some(step)).unwrap();
    }
    pub fn take() -> u64 {
        STEPS.take()
    }
    /// A check of the test build is no work of the daemon.
    pub fn without<T>(check: impl FnOnce() -> T) -> T {
        let before = STEPS.get();
        let value = check();
        STEPS.set(before);
        value
    }
}

const RECOVERY_CAP: Duration = Duration::from_millis(50);

fn snapshot_with<T>(
    scratch: &Scratch,
    kind: StoreKind,
    mut deadline: Option<Instant>,
    mut halt: Option<Halt>,
    read: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
) -> io::Result<T> {
    let start = Instant::now();
    let store = Database::new(scratch, kind)?;
    let mut delay = Duration::from_millis(1);
    let mut attempts = 0;
    loop {
        attempts += 1;
        let timeout = |stage: &str, code: &str, end: Instant| {
            io::Error::new(
                io::ErrorKind::TimedOut,
                format!(
                    "{} snapshot stage={stage} sqlite={code} attempts={attempts} elapsed={:?} budget={:?}",
                    kind.file_name(),
                    start.elapsed(),
                    end.saturating_duration_since(start)
                ),
            )
        };
        // Only setup errors leave this match. In particular, even a 261 from
        // the callback or COMMIT cannot get back into the retry path.
        let (stage, error) = match store.connect(OpenFlags::SQLITE_OPEN_READ_ONLY) {
            Err(error) => ("connect", error),
            Ok(mut db) => match {
                #[cfg(test)]
                steps::count(&mut db);
                halting(&mut db, halt.take()).and_then(|()| store.pin(&mut db))
            } {
                Err(failure) => failure,
                Ok(tx) => {
                    if let Some(end) = deadline
                        && Instant::now() >= end
                    {
                        let code = if attempts > 1 { "261" } else { "none" };
                        return Err(timeout("admission", code, end));
                    }
                    let value = read(&tx).map_err(io::Error::other)?;
                    tx.commit().map_err(io::Error::other)?;
                    return Ok(value);
                }
            },
        };
        // Both tx and db have been dropped. Never sleep on a pinned WAL view.
        let Some(end) = deadline.filter(|_| busy_recovery(&error)) else {
            return Err(error);
        };
        let end = end.min(start + RECOVERY_CAP);
        if delay >= end.saturating_duration_since(Instant::now()) {
            return Err(timeout(stage, "261", end));
        }
        thread::sleep(delay);
        if Instant::now() >= end {
            return Err(timeout(stage, "261", end));
        }
        deadline = Some(end);
        delay = (delay * 2).min(Duration::from_millis(8));
    }
}

type Halt = Box<dyn Fn() -> bool + Send>;

/// Between two looks at `halt`. Each of these steps can wait for the disk.
const STEPS: i32 = 100;

fn halting(db: &mut Connection, halt: Option<Halt>) -> Result<(), (&'static str, io::Error)> {
    if let Some(halt) = halt {
        db.progress_handler(STEPS, Some(halt))
            .map_err(|e| ("connect", io::Error::other(e)))?;
    }
    Ok(())
}

impl Database {
    fn pin<'a>(
        &self,
        db: &'a mut Connection,
    ) -> Result<Transaction<'a>, (&'static str, io::Error)> {
        let tx = db
            .transaction()
            .map_err(|e| ("begin", io::Error::other(e)))?;
        // BEGIN is deferred. The first statement in validate can encounter recovery.
        #[cfg(test)]
        tests::recovery::before_validate().map_err(|e| ("validate", e))?;
        self.validate(&tx).map_err(|e| ("validate", e))?;
        Ok(tx)
    }
}

fn busy_recovery(error: &io::Error) -> bool {
    sqlite(error) == Some(ffi::SQLITE_BUSY_RECOVERY)
}

fn sqlite(error: &io::Error) -> Option<i32> {
    error
        .get_ref()
        .and_then(|e| e.downcast_ref::<rusqlite::Error>())
        .and_then(rusqlite::Error::sqlite_error)
        .map(|e| e.extended_code.get())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "../../tests/writer/aged.rs"]
mod aged;
