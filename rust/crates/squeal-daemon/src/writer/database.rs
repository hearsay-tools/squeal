//! The only path to a SQLite handle. Never create, adopt or migrate a file.
use crate::scratch::Scratch;
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};
use sha2::{Digest, Sha256};
use squeal_store::StoreKind;
use std::{fs, io, sync::Mutex, time::Duration};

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

// Include automatic indexes and triggers, not just versioned table names.
fn fingerprint(db: &Connection) -> rusqlite::Result<[u8; 32]> {
    let mut hash = Sha256::new();
    let mut stmt = db.prepare(
        "SELECT type, name, tbl_name, coalesce(sql,'') FROM sqlite_schema ORDER BY type, name",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        for i in 0..4 {
            let bytes = row.get_ref(i)?.as_bytes()?;
            hash.update(bytes.len().to_le_bytes());
            hash.update(bytes);
        }
    }
    Ok(hash.finalize().into())
}

pub(super) struct Database {
    scratch: Scratch,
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
    let sum = fingerprint(&reference)?;
    *slot = Some(sum);
    Ok(sum)
}

impl Database {
    pub fn new(scratch: &Scratch, kind: StoreKind) -> io::Result<Self> {
        Ok(Self {
            scratch: scratch.clone(),
            kind,
            expected: expected(kind).map_err(io::Error::other)?,
        })
    }

    fn connect(&self, flags: OpenFlags) -> io::Result<Connection> {
        let path = self.scratch.database(self.kind)?;
        let db = Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NOFOLLOW)
            .map_err(io::Error::other)?;
        db.busy_timeout(Duration::ZERO).map_err(io::Error::other)?;
        db.execute_batch("PRAGMA foreign_keys=ON")
            .map_err(io::Error::other)?;
        Ok(db)
    }

    pub fn writer(&self, initialize: bool) -> io::Result<Connection> {
        let fresh = initialize && fs::metadata(self.scratch.database(self.kind)?)?.len() == 0;
        let mut db = self.connect(OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        if db
            .is_readonly(rusqlite::MAIN_DB)
            .map_err(io::Error::other)?
        {
            return Err(io::Error::other("read-only scratch writer"));
        }
        if fresh {
            // File format must be set before the first page, outside BEGIN.
            db.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; PRAGMA journal_mode=WAL;")
                .map_err(io::Error::other)?;
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(io::Error::other)?;
            tx.execute_batch(section(self.kind))
                .map_err(io::Error::other)?;
            self.validate(&tx)?;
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
        if !valid || fingerprint(db).map_err(io::Error::other)? != self.expected {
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
    let store = Database::new(scratch, kind)?;
    let mut db = store.connect(OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let tx = db.transaction().map_err(io::Error::other)?;
    store.validate(&tx)?;
    let value = read(&tx).map_err(io::Error::other)?;
    tx.commit().map_err(io::Error::other)?;
    Ok(value)
}

#[cfg(test)]
mod tests;
