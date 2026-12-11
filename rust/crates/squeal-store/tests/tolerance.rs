//! Spec 032 D5 and D8: the tolerance cases, each on a mutated copy of the contract store, and
//! the read-only rules: no write, one read transaction, a 5 s busy budget.

mod common;

use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use common::{TempDir, load_store};
use rusqlite::{Connection, ErrorCode};
use squeal_store::{ReadOptions, Row, Snapshot, StoreError, StoreKind, dump, read, read_with};

fn mutate(path: &Path, sql: &str) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(sql).unwrap();
    conn.close().unwrap();
}

fn checks(snapshot: &Snapshot<'_>) -> Result<Vec<Row>, StoreError> {
    snapshot.select(
        "checks",
        &["id", "full_name", "templated"],
        "ORDER BY id",
        [],
    )
}

#[test]
fn an_extra_column_is_ignored() {
    // 0.1.303 added `checks.runner` by ALTER TABLE; stores it opened keep the column.
    let dir = TempDir::new("extra-column");
    let path = load_store(dir.path(), StoreKind::Main);
    let before = read(&path, StoreKind::Main, checks).unwrap();
    mutate(
        &path,
        "ALTER TABLE checks ADD COLUMN runner TEXT; UPDATE checks SET runner = 'vitest';",
    );
    let after = read(&path, StoreKind::Main, checks).unwrap();
    assert_eq!(after, before);
    assert_eq!(after.len(), 2);
}

#[test]
fn a_missing_lazy_table_reads_as_empty() {
    let dir = TempDir::new("lazy-table");
    let path = load_store(dir.path(), StoreKind::Code);
    let parts = |s: &Snapshot<'_>| s.select("coverage_parts", &["part"], "", []);
    assert_eq!(read(&path, StoreKind::Code, parts).unwrap().len(), 1);
    mutate(&path, "DROP TABLE coverage_parts;");
    assert_eq!(read(&path, StoreKind::Code, parts).unwrap(), vec![]);

    // A missing versioned table is no store of this kind.
    mutate(&path, "DROP TABLE counts;");
    let counts = |s: &Snapshot<'_>| s.select("counts", &["blob"], "", []);
    let error = read(&path, StoreKind::Code, counts).unwrap_err();
    assert!(matches!(&error, StoreError::MissingTable { table, .. } if table == "counts"));
    assert!(error.to_string().contains("code.sqlite"), "{error}");
}

#[test]
fn an_unknown_meta_key_is_ignored() {
    let dir = TempDir::new("meta-key");
    let path = load_store(dir.path(), StoreKind::Main);
    let keys = read(&path, StoreKind::Main, |s| s.meta_prefixed("")).unwrap();
    assert_eq!(keys.len(), 8);
    let known = |s: &Snapshot<'_>| {
        let values = keys
            .iter()
            .map(|(k, _)| s.meta(k))
            .collect::<Result<Vec<_>, _>>()?;
        Ok((s.meta_prefixed("observed.")?, values))
    };
    let before = read(&path, StoreKind::Main, known).unwrap();
    assert_eq!(before.0.len(), 1);
    mutate(
        &path,
        "INSERT INTO meta (key, value) VALUES
           ('from-a-later-release.0123456789abcdef', '{\"x\":[1]}'),
           ('observed-later.', 'plain text');",
    );
    assert_eq!(read(&path, StoreKind::Main, known).unwrap(), before);
    // The whole store still dumps: the unknown key's JSON object decodes like any meta value.
    let lines = read(&path, StoreKind::Main, dump::rows).unwrap();
    assert!(
        lines
            .iter()
            .any(|line| line.contains("from-a-later-release"))
    );
}

#[test]
fn another_user_version_is_refused_with_the_store_named() {
    let dir = TempDir::new("user-version");
    let path = load_store(dir.path(), StoreKind::Lint);
    mutate(&path, "PRAGMA user_version = 2;");
    let error = read(&path, StoreKind::Lint, |_| Ok(())).unwrap_err();
    assert!(
        matches!(error, StoreError::Version { found: 2, .. }),
        "{error:?}"
    );
    assert_eq!(error.store(), &path);
    let message = error.to_string();
    assert!(message.contains(&*path.to_string_lossy()), "{message}");
    assert!(
        message.contains("lint.sqlite") && message.contains("version 2"),
        "{message}"
    );
}

#[test]
fn a_missing_store_is_named() {
    let dir = TempDir::new("missing");
    let path = dir.path().join("store.sqlite");
    let error = read(&path, StoreKind::Main, |_| Ok(())).unwrap_err();
    assert!(matches!(error, StoreError::Missing { .. }));
    assert!(!path.exists(), "a read creates no store");
}

#[test]
fn the_read_only_connection_refuses_a_write_and_the_file_is_unchanged() {
    let dir = TempDir::new("read-only");
    let path = load_store(dir.path(), StoreKind::Main);
    let bytes = fs::read(&path).unwrap();
    let refused = read(&path, StoreKind::Main, |s| {
        Ok(s.connection()
            .execute("INSERT INTO meta (key, value) VALUES ('w', 'x')", []))
    })
    .unwrap();
    match refused {
        Err(rusqlite::Error::SqliteFailure(failure, _)) => {
            assert_eq!(failure.code, ErrorCode::ReadOnly);
        }
        other => panic!("a write went through: {other:?}"),
    }
    read(&path, StoreKind::Main, dump::rows).unwrap();
    assert_eq!(fs::read(&path).unwrap(), bytes);
    let names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(
        names,
        ["store.sqlite"],
        "no journal or WAL file left beside the store"
    );
}

#[test]
fn a_store_locked_past_the_budget_is_busy() {
    let dir = TempDir::new("busy");
    let path = load_store(dir.path(), StoreKind::Main);
    let writer = Connection::open(&path).unwrap();
    writer.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let options = ReadOptions {
        retry: Duration::from_millis(300),
        ..ReadOptions::default()
    };
    let started = Instant::now();
    let error = read_with(&path, StoreKind::Main, options, |s| s.meta("x")).unwrap_err();
    let elapsed = started.elapsed();
    assert!(matches!(error, StoreError::Busy { .. }), "{error:?}");
    assert!(elapsed >= Duration::from_millis(300), "{elapsed:?}");
    assert!(
        elapsed < Duration::from_millis(1_300),
        "an attempt outlasted the budget: {elapsed:?}"
    );
    assert!(error.to_string().contains("store.sqlite"), "{error}");
    writer.execute_batch("ROLLBACK").unwrap();
}

#[test]
fn a_lock_released_within_the_budget_is_waited_out() {
    let dir = TempDir::new("busy-released");
    let path = load_store(dir.path(), StoreKind::Main);
    let writer = Connection::open(&path).unwrap();
    writer.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let release = thread::spawn(move || {
        thread::sleep(Duration::from_millis(1_500));
        writer.execute_batch("COMMIT").unwrap();
    });
    // Past one busy timeout (1 s): the retry, not SQLite's busy handler alone, waits it out.
    let rows = read(&path, StoreKind::Main, checks).unwrap();
    assert_eq!(rows.len(), 2);
    release.join().unwrap();
}

#[test]
fn the_budget_is_the_cli_read_retry() {
    // `CLI_READ_RETRY_MS` and `STATUS_BUSY_TIMEOUT_MS` in `src/core/status/open.ts`.
    assert_eq!(squeal_store::READ_RETRY, Duration::from_millis(5_000));
    assert_eq!(squeal_store::BUSY_TIMEOUT, Duration::from_millis(1_000));
}
