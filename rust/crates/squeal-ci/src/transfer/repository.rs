//! Repository boundary for `squeal export` and `squeal import` (032-335).
//! Keep the SQLite connection private. No git, socket or file waits in a transaction.
use super::*;
use rusqlite::{OpenFlags, Transaction, TransactionBehavior};
use squeal_store::{
    SCHEMA_VERSION,
    read_only::{ReadOnlyRefusal, open_read_only},
};
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub(super) fn schema() -> &'static str {
    include_str!("../../../../../test/contracts/store/schema.sql")
        .split("\n-- database: ")
        .nth(1)
        .and_then(|s| s.strip_prefix("store.sqlite\n"))
        .expect("missing store.sqlite contract")
}

fn check(db: &Connection) -> Result<()> {
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version != SCHEMA_VERSION {
        return Err(if version > SCHEMA_VERSION {
            "newer-schema"
        } else {
            "unsupported store.sqlite schema"
        }
        .into());
    }
    Ok(())
}

/// The same source, git status and key format as `ci export`.
pub fn export_header(root: &Path, now: i64) -> Result<Value> {
    let mut header = crate::parts::header(root, false, now)?;
    header.insert(WHOLE_SETS, true);
    Ok(header.into())
}

pub fn export_at(path: &Path, worktree: &str, header: &Value) -> Result<ExportedResults> {
    let store =
        open_read_only(path, 5000).map_err(|why| format!("cannot read store.sqlite: {why:?}"))?;
    check(store.connection())?;
    let result = export::from_connection(store.connection(), worktree, header)?;
    if store.changed() {
        return Err("store.sqlite changed during the read; run the command again".into());
    }
    Ok(result)
}

fn open_failure(why: ReadOnlyRefusal) -> String {
    match why {
        ReadOnlyRefusal::Unreadable(message)
            if message == "file is not a database"
                || message == "database disk image is malformed" =>
        {
            "corrupt".into()
        }
        other => format!("cannot read store.sqlite: {other:?}"),
    }
}

pub fn environments_at(path: &Path, worktree: &str) -> Result<Vec<Value>> {
    if !path.try_exists()? {
        return Ok(vec![]);
    }
    let store = open_read_only(path, 5000).map_err(open_failure)?;
    check(store.connection())?;
    let local = environment::local(store.connection(), worktree)?;
    if store.changed() {
        return Err("store.sqlite changed during the read; run the command again".into());
    }
    Ok(local)
}

/// One writer at a time. Wait for admission to each slice, not after reading its inputs.
pub(super) fn begin(db: &Connection) -> Result<Transaction<'_>> {
    let start = Instant::now();
    match Transaction::new_unchecked(db, TransactionBehavior::Immediate) {
        Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) => {
            let ms = start.elapsed().as_millis();
            Err(format!("store busy, waited {ms} ms: another process holds the store's lock; run the command again once it is released").into())
        }
        other => Ok(other?),
    }
}

/// An import can precede the first daemon. Never migrate an existing database or
/// initialize a missing one on a dry run. Existing dry runs roll back as in D3.
pub fn import_at(
    path: &Path,
    bundle: &Value,
    options: ImportOptions<'_>,
    here: &Rekeying<'_>,
) -> Result<ImportCounts> {
    parse_bundle(bundle.clone())?;
    validate_import(bundle)?;
    if options.dry_run && !path.try_exists()? {
        return import_results(&ScratchStore::new()?, bundle, options, Some(here));
    }
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    if !options.dry_run {
        std::fs::create_dir_all(path.parent().ok_or("no store directory")?)?;
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let fresh = !path.try_exists()?;
    let db = Connection::open_with_flags(path, flags)?;
    db.busy_timeout(Duration::from_secs(10))?;
    if fresh {
        db.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; PRAGMA journal_mode=WAL;")?;
        let tx = begin(&db)?;
        // Another first import could have initialized the file before admission.
        if !tx
            .prepare("SELECT 1 FROM sqlite_schema LIMIT 1")?
            .exists([])?
        {
            tx.execute_batch(schema())?;
        }
        tx.commit()?;
    }
    check(&db)?;
    db.execute_batch(
        "PRAGMA foreign_keys=ON; PRAGMA synchronous=NORMAL; PRAGMA journal_size_limit=67108864;",
    )?;
    squeal_store::withdrawn::hide(&db, false)?;
    if options.dry_run {
        db.execute_batch("PRAGMA cache_spill=OFF")?;
    }
    import_slices(&db, bundle, options, Some(here), &crate::parts::now)
}

/// Only create transfer's missing lazy tables, using their frozen D5 definitions.
pub(super) fn ensure_tables(db: &Connection) -> Result<()> {
    for name in [
        "import_files",
        "import_exported_files",
        "imports",
        "import_identities",
        "import_rekeys",
        "environments",
        "worktree_environment_hashes",
    ] {
        if !db.table_exists(None, name)? {
            let start = format!("CREATE TABLE {name} (");
            let sql = schema()
                .split("\n\n")
                .find(|s| s.starts_with(&start))
                .ok_or_else(|| format!("missing {name} in store schema"))?;
            db.execute_batch(sql)?;
        }
    }
    Ok(())
}
