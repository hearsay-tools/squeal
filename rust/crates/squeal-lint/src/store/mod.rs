//! Scratch SQL shared by a standalone owner and the daemon's borrowed transactions.
mod backend;
mod batch;
mod codec;
mod prune;
mod results;
mod transitions;
mod views;

use crate::core::LintCheckId;
pub(crate) use backend::read;
pub use backend::{LintBackend, LintQuery};
pub use batch::LintBatch;
pub use prune::*;
pub use results::*;
use rusqlite::{Connection, Error, OptionalExtension, Result, Transaction, TransactionBehavior};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
pub use transitions::*;
pub use views::*;

pub const LINT_SCHEMA_VERSION: i64 = 1;
pub struct LintStore<C = ScratchConnection> {
    db: C,
}

/// The caller controls commit and rollback. Propagate errors to the transaction
/// owner: a failed operation may already have executed some of its statements.
pub type LintTx<'a> = LintStore<&'a Connection>;

impl<'a> LintTx<'a> {
    pub fn new(tx: &'a Transaction<'_>) -> Self {
        Self { db: tx }
    }
}

pub trait LintConnection: std::ops::Deref<Target = Connection> {
    const BORROWED: bool;
}
impl LintConnection for &Connection {
    const BORROWED: bool = true;
}
impl LintConnection for ScratchConnection {
    const BORROWED: bool = false;
}
impl std::ops::Deref for ScratchConnection {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        &self.db
    }
}
pub struct ScratchConnection {
    db: Connection,
    path: PathBuf,
}

impl LintStore {
    /// `dir` must be a dedicated scratch directory, not a git common directory.
    pub fn open_scratch(dir: &Path) -> Result<Self> {
        Self::open_with(dir, true, Duration::from_secs(1))
    }
    pub(crate) fn open_with(dir: &Path, create: bool, timeout: Duration) -> Result<Self> {
        use rusqlite::OpenFlags;
        // Resolve a symlinked TMPDIR (/var on macOS), never the database leaf.
        let parent = dir
            .canonicalize()
            .map_err(|_| Error::InvalidPath(dir.to_owned()))?;
        let path = parent.join("lint.sqlite");
        let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW;
        if create {
            flags |= OpenFlags::SQLITE_OPEN_CREATE;
        }
        let db = Connection::open_with_flags(&path, flags)?;
        db.busy_timeout(timeout)?;
        let version = || -> Result<i64> {
            let v = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
            if v > LINT_SCHEMA_VERSION {
                return Err(Error::IntegralValueOutOfRange(0, v));
            }
            Ok(v)
        };
        let migrate = version()? == 0;
        if db.pragma_query_value(None, "page_count", |r| r.get::<_, i64>(0))? == 0 {
            db.execute_batch("PRAGMA auto_vacuum=INCREMENTAL")?;
        }
        let start = Instant::now();
        loop {
            match db.query_row("PRAGMA journal_mode=WAL", [], |r| r.get::<_, String>(0)) {
                Ok(mode) if mode == "wal" => break,
                Err(e) if e.sqlite_error_code() != Some(rusqlite::ErrorCode::DatabaseBusy) => {
                    return Err(e);
                }
                result if start.elapsed() >= timeout => {
                    return Err(result.err().unwrap_or(Error::ExecuteReturnedResults));
                }
                _ => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        db.execute_batch(
            "PRAGMA synchronous=NORMAL; PRAGMA journal_size_limit=67108864;
            PRAGMA cache_size=-2048; PRAGMA cache_spill=OFF; PRAGMA temp_store=MEMORY;",
        )?;
        if migrate || create && !has_views_index(&db)? {
            let tx = Transaction::new_unchecked(&db, TransactionBehavior::Immediate)?;
            if version()? == 0 {
                tx.execute_batch(include_str!("v1.sql"))?;
                tx.pragma_update(None, "user_version", LINT_SCHEMA_VERSION)?;
            }
            if create && !has_views_index(&db)? {
                tx.execute_batch("CREATE INDEX views_by_check ON views (check_id)")?;
            }
            tx.commit()?;
        }
        Ok(Self {
            db: ScratchConnection { db, path },
        })
    }
    pub fn path(&self) -> &Path {
        &self.db.path
    }
    pub fn connection(&self) -> &Connection {
        &self.db
    }
}

impl<C: LintConnection> LintStore<C> {
    /// Local database work only. Never wait for git or a provider inside a transaction.
    pub fn transaction<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        if C::BORROWED {
            work()
        } else if self.db.is_autocommit() {
            let tx = Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)?;
            let value = work()?;
            tx.commit()?;
            Ok(value)
        } else {
            self.db.execute_batch("SAVEPOINT lint_nested")?;
            let mut rollback = Rollback(Some(&self.db));
            let value = work()?;
            self.db.execute_batch("RELEASE lint_nested")?;
            rollback.0 = None;
            Ok(value)
        }
    }
    pub fn read<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        if C::BORROWED || !self.db.is_autocommit() {
            return work();
        }
        let tx = self.db.unchecked_transaction()?;
        let value = work()?;
        tx.rollback()?;
        Ok(value)
    }
    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        self.db
            .query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
            .optional()
    }
    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute(
            "INSERT INTO meta(key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET
               value=excluded.value",
            [key, value],
        )?;
        Ok(())
    }
    pub fn delete_meta(&self, key: &str) -> Result<()> {
        self.db.execute("DELETE FROM meta WHERE key=?", [key])?;
        Ok(())
    }
    pub fn find_check(&self, check: &LintCheckId) -> Result<Option<i64>> {
        self.db
            .prepare("SELECT id FROM checks WHERE path=? AND tool=?")?
            .query_row((&check.path, check.tool.as_str()), |r| r.get(0))
            .optional()
    }
    pub fn ensure_check(&self, check: &LintCheckId) -> Result<i64> {
        self.db
            .prepare("INSERT INTO checks(path,tool) VALUES (?,?) ON CONFLICT DO NOTHING")?
            .execute((&check.path, check.tool.as_str()))?;
        self.find_check(check)?.ok_or(Error::QueryReturnedNoRows)
    }
}
fn has_views_index(db: &Connection) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='index' AND
               name='views_by_check')",
        [],
        |r| r.get(0),
    )
}

/// Like rusqlite's Transaction, undo a nested scope even on unwind.
struct Rollback<'a>(Option<&'a Connection>);
impl Drop for Rollback<'_> {
    fn drop(&mut self) {
        if let Some(db) = self.0 {
            let _ = db.execute_batch("ROLLBACK TO lint_nested; RELEASE lint_nested");
        }
    }
}
