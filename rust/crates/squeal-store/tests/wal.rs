//! Spec 032 D8 on a WAL store, as the daemons leave theirs (review wave 1 B5, not repaired by
//! the coordinator's ruling): a read writes nothing to the database or the WAL, and sees a
//! commit still in the WAL. It may create `-wal` and `-shm` beside a clean store, as
//! TypeScript's `withStatusStore` read does (`read`'s documentation).

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{TempDir, load_store};
use rusqlite::{Connection, ErrorCode};
use squeal_store::{StoreKind, read};

/// The contract store switched to WAL and closed cleanly: SQLite checkpoints the WAL into the
/// file and removes `-wal` and `-shm` when its last connection closes.
fn clean_wal_store(dir: &Path) -> PathBuf {
    let path = load_store(dir, StoreKind::Main);
    let conn = Connection::open(&path).unwrap();
    let mode: String = conn
        .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
    conn.close().unwrap();
    path
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// What a write through the read's own connection gives.
fn write_refused(path: &Path) -> Option<ErrorCode> {
    read(path, StoreKind::Main, |s| {
        let write = s
            .connection()
            .execute("INSERT INTO meta (key, value) VALUES ('w', 'x')", []);
        Ok(match write {
            Err(rusqlite::Error::SqliteFailure(failure, _)) => Some(failure.code),
            _ => None,
        })
    })
    .unwrap()
}

#[test]
fn a_clean_wal_store_reads_and_its_database_bytes_stay() {
    let dir = TempDir::new("wal-clean");
    let path = clean_wal_store(dir.path());
    assert_eq!(names(dir.path()), ["store.sqlite"]);
    let bytes = fs::read(&path).unwrap();
    let meta = read(&path, StoreKind::Main, |s| s.meta_prefixed("")).unwrap();
    assert!(!meta.is_empty(), "the contract's meta rows read");
    assert_eq!(write_refused(&path), Some(ErrorCode::ReadOnly));
    assert_eq!(
        fs::read(&path).unwrap(),
        bytes,
        "the database file is unchanged"
    );
    // The sidecars a WAL reader opens: SQLite creates both when they are missing, as it does
    // for TypeScript's `withStatusStore` read, and a read-only connection's close removes
    // neither. The WAL holds no frame: nothing was written.
    assert_eq!(
        names(dir.path()),
        ["store.sqlite", "store.sqlite-shm", "store.sqlite-wal"]
    );
    assert_eq!(
        fs::metadata(sidecar(&path, "-wal")).unwrap().len(),
        0,
        "an empty WAL"
    );
}

#[test]
fn a_commit_still_in_the_wal_is_read_beside_an_idle_writer() {
    let dir = TempDir::new("wal-active");
    let path = clean_wal_store(dir.path());
    // A daemon's connection: a commit it keeps in the WAL (no checkpoint), then idle.
    let writer = Connection::open(&path).unwrap();
    writer
        .execute_batch(
            "PRAGMA wal_autocheckpoint = 0;
             INSERT INTO meta (key, value) VALUES ('wal-only', 'fresh');",
        )
        .unwrap();
    let wal = sidecar(&path, "-wal");
    let (bytes, wal_bytes) = (fs::read(&path).unwrap(), fs::read(&wal).unwrap());
    assert!(!wal_bytes.is_empty(), "the commit is in the WAL");
    let marker: &[u8] = b"wal-only";
    assert!(
        !bytes.windows(marker.len()).any(|w| w == marker),
        "the commit is not in the database file yet"
    );

    let fresh = read(&path, StoreKind::Main, |s| s.meta("wal-only")).unwrap();
    assert_eq!(fresh.as_deref(), Some("fresh"));
    assert_eq!(write_refused(&path), Some(ErrorCode::ReadOnly));

    assert_eq!(
        fs::read(&path).unwrap(),
        bytes,
        "the database file is unchanged"
    );
    assert_eq!(fs::read(&wal).unwrap(), wal_bytes, "the WAL is unchanged");
    writer.close().unwrap();
}
