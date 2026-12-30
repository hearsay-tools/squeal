//! One short read transaction on a store opened read-only (spec 032 D8).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::{Connection, ErrorCode, OpenFlags, Params};

use crate::{Row, StoreError, StoreKind, Stored};

/// The `user_version` of every store this reader knows. Any other is refused (spec 032 D8).
pub const SCHEMA_VERSION: i64 = 1;

/// How long a read keeps trying a busy store: TypeScript's `CLI_READ_RETRY_MS`
/// (`src/core/status/open.ts`).
pub const READ_RETRY: Duration = Duration::from_millis(5_000);

/// The busy timeout of one attempt: TypeScript's `STATUS_BUSY_TIMEOUT_MS`.
pub const BUSY_TIMEOUT: Duration = Duration::from_millis(1_000);

/// The pause between two attempts, so a lock that fails a read at once is not spun on.
const BUSY_PAUSE: Duration = Duration::from_millis(50);

/// See [`unsynced`].
static UNSYNCED: AtomicBool = AtomicBool::new(false);

/// 032-916: an edit can be on disk that no store has. From now on this process reads each
/// current state as `unknown`. For a command that prints and ends, never for a daemon.
pub fn unsynced() {
    UNSYNCED.store(true, Ordering::Relaxed);
}

/// See [`until`].
static LIMIT: OnceLock<Instant> = OnceLock::new();

/// 032-1207: from now on no read of this process waits for a locked store past `end`; after it
/// each read still makes one attempt. The first call holds. For a command whose time is up and
/// that only prints its answer, never for a daemon.
pub fn until(end: Instant) {
    let _ = LIMIT.set(end);
}

/// Hides the table behind a view of this connection. It writes nothing to the store.
fn doubt(conn: &Connection) -> rusqlite::Result<()> {
    let columns: Vec<String> = conn
        .prepare("SELECT name FROM pragma_table_info('known_states')")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    if columns.is_empty() {
        return Ok(());
    }
    let columns = columns.iter().map(|c| match c.as_str() {
        "validity" => {
            "CASE validity WHEN 'current' THEN 'unknown' ELSE validity END AS validity".into()
        }
        c => quote_identifier(c),
    });
    let columns = columns.collect::<Vec<_>>().join(", ");
    conn.execute_batch(&format!(
        "CREATE TEMP VIEW known_states AS SELECT {columns} FROM main.known_states"
    ))
}

/// The retry budget and the busy timeout of each attempt.
#[derive(Debug, Clone, Copy)]
pub struct ReadOptions {
    pub retry: Duration,
    pub busy_timeout: Duration,
}

impl ReadOptions {
    /// One attempt under the default busy timeout: how TypeScript opens the optional code and
    /// lint stores (`DEFAULT_BUSY_TIMEOUT_MS`, `codeSource`, `openForReading`), giving up on a
    /// store still locked after it.
    pub const ONCE: ReadOptions = ReadOptions {
        retry: Duration::ZERO,
        busy_timeout: BUSY_TIMEOUT,
    };
}

impl Default for ReadOptions {
    fn default() -> Self {
        Self {
            retry: READ_RETRY,
            busy_timeout: BUSY_TIMEOUT,
        }
    }
}

/// [`read_with`] under the default budget: 5 s of retries, 1 s busy timeout per attempt.
///
/// Sidecar files (review wave 1 B5, kept by the coordinator's ruling): on a WAL store, SQLite's
/// reader opens `-wal` and `-shm` and creates them when they are missing, as on a store whose
/// last writer closed cleanly. The read writes no frame to the WAL and no byte to the database
/// (`tests/wal.rs`), and a commit still in the WAL is visible. TypeScript's `status` read
/// (`withStatusStore`, `src/core/status/open.ts`) creates the same two files, and D8 does not
/// forbid them. TypeScript's `ps` read (`openReadOnly`, `src/core/ps/work.ts`) has a path that
/// creates none: with no `-wal`, or an empty one, it opens the file `immutable`, and checks the
/// file's stat after the read; a `-wal` with frames and no `-shm` it reports as unknown. A Rust
/// `ps` would need that path, not this one.
pub fn read<T>(
    path: &Path,
    kind: StoreKind,
    f: impl FnMut(&Snapshot<'_>) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    read_with(path, kind, ReadOptions::default(), f)
}

/// Runs `f` in one read transaction on the store at `path`, opened read-only. A busy store is
/// tried again, each attempt in a new connection and transaction, until `options.retry` is spent;
/// an attempt's busy timeout never outlasts what is left of it. `f` may run more than once.
/// Nothing is written: no WAL switch, no pragma that writes, no migration, and closing a
/// read-only connection checkpoints nothing.
pub fn read_with<T>(
    path: &Path,
    kind: StoreKind,
    options: ReadOptions,
    f: impl FnMut(&Snapshot<'_>) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    read_with_setup(path, kind, options, |_| {}, f)
}

/// Like `read_with`, with a test hook to trace each attempt's read-only connection.
pub fn read_with_setup<T>(
    path: &Path,
    kind: StoreKind,
    options: ReadOptions,
    mut setup: impl FnMut(&mut Connection),
    mut f: impl FnMut(&Snapshot<'_>) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let started = Instant::now();
    let limit = LIMIT
        .get()
        .map(|end| end.saturating_duration_since(started));
    let options = limit.map_or(options, |left| ReadOptions {
        retry: options.retry.min(left),
        busy_timeout: options.busy_timeout.min(left),
    });
    loop {
        let left = options.retry.saturating_sub(started.elapsed());
        let attempt = if options.retry.is_zero() {
            options.busy_timeout
        } else {
            options.busy_timeout.min(left).max(Duration::from_millis(1))
        };
        match read_once(path, kind, attempt, &mut setup, &mut f) {
            Err(error) if is_busy(&error) => {
                let waited = started.elapsed();
                if waited >= options.retry {
                    return Err(StoreError::Busy {
                        store: path.to_owned(),
                        waited,
                    });
                }
                thread::sleep(BUSY_PAUSE.min(options.retry - waited));
            }
            other => return other,
        }
    }
}

fn read_once<T>(
    path: &Path,
    kind: StoreKind,
    busy_timeout: Duration,
    setup: &mut impl FnMut(&mut Connection),
    f: &mut impl FnMut(&Snapshot<'_>) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    if !path.exists() {
        return Err(StoreError::Missing {
            store: path.to_owned(),
        });
    }
    let sqlite = sqlite_error(path);
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    // Private development stores must never follow a link to a live database.
    let flags = if path.parent().is_some_and(|p| p.ends_with("squeal-dev")) {
        flags | OpenFlags::SQLITE_OPEN_NOFOLLOW
    } else {
        flags
    };
    let mut conn = Connection::open_with_flags(path, flags).map_err(&sqlite)?;
    conn.busy_timeout(busy_timeout).map_err(&sqlite)?;
    setup(&mut conn);
    // A deferred transaction: the version check below takes the read snapshot, so the version
    // and every row `f` reads come from one moment of the store.
    let transaction = conn.unchecked_transaction().map_err(&sqlite)?;
    let found: i64 = conn
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(&sqlite)?;
    if found != SCHEMA_VERSION {
        return Err(StoreError::Version {
            store: path.to_owned(),
            found,
        });
    }
    if kind == StoreKind::Main && UNSYNCED.load(Ordering::Relaxed) {
        doubt(&conn).map_err(&sqlite)?;
    }
    let snapshot = Snapshot {
        conn: &conn,
        kind,
        store: path.to_owned(),
    };
    let value = f(&snapshot)?;
    transaction.commit().map_err(&sqlite)?;
    conn.close().map_err(|(_, error)| sqlite(error))?;
    Ok(value)
}

fn is_busy(error: &StoreError) -> bool {
    matches!(
        error,
        StoreError::Sqlite { source: rusqlite::Error::SqliteFailure(failure, _), .. }
            if matches!(failure.code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    )
}

fn sqlite_error(store: &Path) -> impl Fn(rusqlite::Error) -> StoreError + '_ {
    move |source| StoreError::Sqlite {
        store: store.to_owned(),
        source,
    }
}

/// A store inside one read transaction.
pub struct Snapshot<'c> {
    conn: &'c Connection,
    kind: StoreKind,
    store: PathBuf,
}

impl<'c> Snapshot<'c> {
    /// Reuse an already validated scratch transaction. No open, validation or commit here.
    /// The caller owns the transaction and its access mode, including on a writer.
    pub fn borrowed(tx: &'c rusqlite::Transaction<'_>, kind: StoreKind) -> Self {
        Self {
            conn: tx,
            kind,
            store: kind.file_name().into(),
        }
    }

    pub fn kind(&self) -> StoreKind {
        self.kind
    }

    /// The store's path, for messages.
    pub fn store(&self) -> &Path {
        &self.store
    }

    /// Underlying connection. Read-only except when borrowing a scratch writer transaction.
    pub fn connection(&self) -> &Connection {
        self.conn
    }

    /// Maps a SQLite error to one that names this store.
    pub fn error(&self, source: rusqlite::Error) -> StoreError {
        StoreError::Sqlite {
            store: self.store.clone(),
            source,
        }
    }

    /// `JSON.parse` of `column`'s `text` (`codec.ts`'s `json`); a refusal is a
    /// [`StoreError::Json`] that keeps the text.
    pub fn json(&self, column: &str, text: &str) -> Result<squeal_json::Value, StoreError> {
        squeal_json::parse(text).map_err(|_| StoreError::Json {
            store: self.store.clone(),
            column: column.to_owned(),
            text: text.to_owned(),
        })
    }

    pub fn has_table(&self, table: &str) -> Result<bool, StoreError> {
        self.conn
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = ?1",
                [table],
                |row| row.get::<_, i64>(0),
            )
            .map(|count| count > 0)
            .map_err(|e| self.error(e))
    }

    /// `SELECT <columns> FROM <table> <tail>` with `params`, the columns by name, so columns the
    /// store has beyond them are ignored. A missing lazy table gives no rows; a missing
    /// versioned table is [`StoreError::MissingTable`].
    pub fn select(
        &self,
        table: &str,
        columns: &[&str],
        tail: &str,
        params: impl Params,
    ) -> Result<Vec<Row>, StoreError> {
        if !self.has_table(table)? {
            if self.kind.is_lazy(table) {
                return Ok(Vec::new());
            }
            let store = self.store.clone();
            return Err(StoreError::MissingTable {
                store,
                table: table.to_owned(),
            });
        }
        let names: Arc<[String]> = columns.iter().map(|c| (*c).to_owned()).collect();
        let list: Vec<String> = columns.iter().map(|c| quote_identifier(c)).collect();
        let sql = format!(
            "SELECT {} FROM {} {tail}",
            list.join(", "),
            quote_identifier(table)
        );
        let mut statement = self.conn.prepare(&sql).map_err(|e| self.error(e))?;
        let rows = statement
            .query_map(params, |row| {
                let values = (0..names.len())
                    .map(|i| row.get_ref(i).map(Stored::from_ref))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(Row {
                    columns: Arc::clone(&names),
                    values,
                })
            })
            .map_err(|e| self.error(e))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| self.error(e))
    }

    /// The `meta` value at `key`, `None` when there is none. Keys this reader does not know are
    /// never read, so a store holding them reads the same.
    pub fn meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        let rows = self.select("meta", &["value"], "WHERE key = ?1", [key])?;
        Ok(rows
            .first()
            .and_then(|row| row.get("value")?.as_text().map(str::to_owned)))
    }

    /// Every `meta` key that starts with `prefix` and its value, in key order: one family, such
    /// as `observed.` or `states-marker.`.
    pub fn meta_prefixed(&self, prefix: &str) -> Result<Vec<(String, String)>, StoreError> {
        let tail = "WHERE substr(key, 1, length(?1)) = ?1 ORDER BY key";
        let rows = self.select("meta", &["key", "value"], tail, [prefix])?;
        Ok(rows
            .iter()
            .filter_map(|row| {
                let key = row.get("key")?.as_text()?;
                let value = row.get("value")?.as_text()?;
                Some((key.to_owned(), value.to_owned()))
            })
            .collect())
    }
}

/// `name` as a SQL identifier: in double quotes, a quote doubled.
pub(crate) fn quote_identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

#[cfg(test)]
#[test]
fn borrowed_snapshot_sees_only_the_callers_transaction_and_leaves_it_open() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE meta(key TEXT, value TEXT)")
        .unwrap();
    let tx = db.transaction().unwrap();
    tx.execute("INSERT INTO meta VALUES('marker','seed')", [])
        .unwrap();
    let view = Snapshot::borrowed(&tx, StoreKind::Main);
    assert_eq!(view.meta("marker").unwrap().as_deref(), Some("seed"));
    tx.rollback().unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM meta", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
}
