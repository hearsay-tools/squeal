//! Scratch-only v1 code store. No discovery, migration or writes to existing files.
mod coverage;
pub(crate) mod parts;
mod prune;
mod recount;
pub use coverage::{COVERAGE_RECORD_VERSION, CoverageRecord, CoverageSource};
pub use parts::CoverageParts;
pub(crate) use parts::{Parts, Record};
pub use prune::{Prune, Removed};
pub(crate) use recount::Recount;
mod counts;
pub(crate) use counts::CountRow;
mod history;
mod statements;
mod states;
pub use history::Transition;
use rusqlite::{Connection, OptionalExtension, Result, TransactionBehavior, params};
pub use squeal_code::store::{CodeCheck, CodeFile, CodeState, Measure, Outcome, Told, ViewEntry};
use statements::{Borrowed, Database};
use std::ops::Deref;
use std::path::{Path, PathBuf};

/// Only the standalone scratch owner can open or finish transactions.
pub struct Store<C = Scratch> {
    db: C,
}
/// A view of a caller-owned transaction, never a new connection or savepoint.
pub type StoreTx<'a> = Store<Borrowed<'a>>;
impl<'a> StoreTx<'a> {
    pub fn new(tx: &'a rusqlite::Transaction<'_>) -> Self {
        Self {
            db: Borrowed::new(tx),
        }
    }
}

pub struct Scratch {
    db: Connection,
    path: PathBuf,
}
impl Deref for Scratch {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        &self.db
    }
}
impl Store {
    /// Reserve a fresh file in the caller's scratch directory. In particular a
    /// symlink or an existing database is rejected before SQLite sees the path.
    pub fn create_scratch(directory: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let path = directory.canonicalize()?.join("code.sqlite");
        std::fs::File::create_new(&path)?;
        let mut db = Connection::open_with_flags(
            &path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        db.execute_batch(
            "PRAGMA busy_timeout=1000; PRAGMA auto_vacuum=INCREMENTAL;
          PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA journal_size_limit=67108864;
          PRAGMA cache_size=-16384; PRAGMA temp_store=MEMORY;",
        )?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.commit()?;
        Ok(Self {
            db: Scratch { db, path },
        })
    }
    pub fn path(&self) -> &Path {
        &self.db.path
    }
    pub fn connection(&self) -> &Connection {
        &self.db
    }
    /// Only internal, synchronous database work may enter a writer transaction.
    pub(crate) fn write<T>(
        &self,
        f: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<T>,
    ) -> Result<T> {
        let tx = rusqlite::Transaction::new_unchecked(&self.db, TransactionBehavior::Immediate)?;
        let result = f(&tx)?;
        tx.commit()?;
        Ok(result)
    }
    pub(crate) fn snapshot<T>(
        &self,
        f: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<T>,
    ) -> Result<T> {
        let tx = self.db.unchecked_transaction()?;
        let result = f(&tx)?;
        tx.commit()?;
        Ok(result)
    }
}
impl<C: Database> Store<C> {
    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        self.db
            .query_cached("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
            .optional()
    }
    pub fn set_meta(&self, key: &str, value: Option<&str>) -> Result<()> {
        if let Some(value) = value {
            let sql = "INSERT INTO meta(key, value) VALUES (?,?) ON CONFLICT(key) DO UPDATE SET
            value=excluded.value";
            self.db.execute_cached(sql, params![key, value])?;
        } else {
            self.db
                .execute_cached("DELETE FROM meta WHERE key=?", [key])?;
        }
        Ok(())
    }
    pub fn set_while_present(&self, key: &str, value: &str, present: &str) -> Result<()> {
        let sql =
            "INSERT INTO meta(key, value) SELECT ?,? WHERE EXISTS(SELECT 1 FROM meta WHERE key=?)
            ON CONFLICT(key) DO UPDATE SET value=excluded.value";
        self.db.execute_cached(sql, [key, value, present])?;
        Ok(())
    }
}

/// Pre-encoded metadata, including explicit deletions. Order matters when a
/// policy switch and the following judgment both change a summary.
#[derive(Default)]
pub(crate) struct Metadata(Vec<(String, Option<String>)>);
impl Metadata {
    pub fn set(&mut self, key: String, value: Option<String>) {
        self.0.push((key, value));
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn apply(&self, db: &StoreTx) -> Result<()> {
        for (key, value) in &self.0 {
            db.set_meta(key, value.as_deref())?;
        }
        Ok(())
    }
}
