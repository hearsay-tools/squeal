use super::*;
use std::{fs, os::unix::fs::PermissionsExt};

// Frozen sqlite_schema text from TypeScript v1 (including whitespace).
const MODULES: &str = "CREATE TABLE loaded_modules (
  project TEXT NOT NULL,
  path TEXT NOT NULL,
  key TEXT NOT NULL,
  recorded_at INTEGER NOT NULL,
  modules TEXT NOT NULL,
  PRIMARY KEY (project, path, key)
) STRICT, WITHOUT ROWID";
const BY_BLOB: &str = "CREATE INDEX states_by_blob ON states (blob)";
const CHECKS_RUNNER: &str = "ALTER TABLE checks ADD COLUMN runner TEXT";
const RESULTS_RUNNER: &str = "ALTER TABLE results ADD COLUMN runner TEXT";

fn fixture(kind: StoreKind, live: bool, sql: &str) -> (tempfile::TempDir, Database) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = if live {
        Scratch::ensure_live(&root)
    } else {
        Scratch::initialize(&root)
    }
    .unwrap();
    let store = Database::new(&scratch, kind).unwrap();
    store.writer(true).unwrap().execute_batch(sql).unwrap();
    (tmp, store)
}

// Exercise the same result writer as the integration tests, from inside the crate.
mod result_fixture {
    use crate as squeal_daemon;
    include!("../results/fixture.rs");
}

#[test]
fn live_main_writes_and_reads_with_both_legacy_runner_columns() {
    let (_tmp, store) = fixture(
        StoreKind::Main,
        true,
        &format!("{CHECKS_RUNNER}; {RESULTS_RUNNER}"),
    );
    let mut db = store.writer(true).unwrap();
    result_fixture::inventory(&mut db, "wt", Some("key"));
    result_fixture::run(&mut db, "wt", "key", "run", &[("case", "pass")]);
    let outcome: String = snapshot(&store.scratch, store.kind, |tx| {
        tx.query_one(
            "SELECT r.outcome FROM checks c JOIN results r ON r.check_id=c.id
             WHERE c.full_name='case' AND r.key='key' AND c.runner IS NULL AND r.runner IS NULL",
            [],
            |row| row.get(0),
        )
    })
    .unwrap();
    assert_eq!(outcome, "pass");
}

#[test]
fn live_main_completes_lazy_tables_and_preserves_loaded_modules() {
    let (_tmp, store) = fixture(
        StoreKind::Main,
        true,
        &format!(
            "{MODULES};
        INSERT INTO loaded_modules VALUES ('app', 'test', 'key', 12, '[]');
        ALTER TABLE checks ADD COLUMN runner TEXT;
        DROP TABLE import_files; DROP TABLE imports; DROP TABLE state_born;
        DROP TABLE test_file_closure_paths;"
        ),
    );
    assert_invalid_snapshot(&store);
    let db = store.writer(true).unwrap();
    store.validate(&db).unwrap();
    snapshot(&store.scratch, store.kind, |tx| {
        assert!(tx.is_readonly(rusqlite::MAIN_DB)?);
        tx.prepare("SELECT * FROM import_files, imports, state_born, test_file_closure_paths")?;
        // WITHOUT ROWID: no separate sqlite_autoindex row to exempt.
        let mut stmt =
            tx.prepare("SELECT sql FROM sqlite_schema WHERE tbl_name='loaded_modules'")?;
        assert_eq!(stmt.query_one([], |r| r.get::<_, String>(0))?, MODULES);
        let modules: String =
            tx.query_one("SELECT modules FROM loaded_modules", [], |r| r.get(0))?;
        assert_eq!(modules, "[]");
        Ok(())
    })
    .unwrap();
}

#[test]
fn live_code_completes_lazy_indexes_and_preserves_states_by_blob() {
    let (_tmp, store) = fixture(
        StoreKind::Code,
        true,
        &format!(
            "{BY_BLOB};
        DROP INDEX states_complexity_blob; DROP INDEX states_non_pass;"
        ),
    );
    assert_invalid_snapshot(&store);
    let db = store.writer(true).unwrap();
    store.validate(&db).unwrap();
    snapshot(&store.scratch, store.kind, |tx| {
        assert!(tx.is_readonly(rusqlite::MAIN_DB)?);
        let sql: String = tx.query_one(
            "SELECT sql FROM sqlite_schema WHERE name='states_by_blob'",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(sql, BY_BLOB);
        let restored: i64 = tx.query_one(
            "SELECT count(*) FROM sqlite_schema
             WHERE name IN ('states_complexity_blob','states_non_pass')",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(restored, 2);
        Ok(())
    })
    .unwrap();
}

fn assert_invalid_snapshot(store: &Database) {
    let err = snapshot(&store.scratch, store.kind, |_| Ok(())).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
}

#[test]
fn retired_exceptions_require_live_store_exact_kind_and_exact_schema() {
    use StoreKind::{Code, Main};
    for (kind, live, sql) in [
        (Main, false, MODULES.to_owned()),
        (Main, false, CHECKS_RUNNER.to_owned()),
        (Main, false, RESULTS_RUNNER.to_owned()),
        (StoreKind::Lint, true, RESULTS_RUNNER.to_owned()),
        (Main, true, RESULTS_RUNNER.replace("TEXT", "BLOB")),
        (Code, false, BY_BLOB.to_owned()),
        (Code, true, MODULES.to_owned()),
        (Main, true, format!("CREATE TABLE states(blob); {BY_BLOB}")),
        (Main, true, MODULES.replace("modules TEXT", "modules BLOB")),
        (Code, true, BY_BLOB.replace("(blob)", "(check_id)")),
        (Main, true, MODULES.replace("key TEXT", "key  TEXT")),
        (Code, true, BY_BLOB.replace("(blob)", "( blob )")),
        (
            Main,
            true,
            format!("{MODULES}; CREATE TABLE unexpected(id)"),
        ),
        (
            Main,
            true,
            format!("{MODULES}; CREATE INDEX extra ON loaded_modules(path)"),
        ),
        (
            Main,
            true,
            format!(
                "{MODULES}; CREATE TRIGGER extra AFTER DELETE ON loaded_modules BEGIN SELECT 1; END"
            ),
        ),
        (Code, true, format!("{BY_BLOB}; {CHECKS_RUNNER}")),
    ] {
        let (_tmp, store) = fixture(kind, live, &sql);
        let err = store.writer(true).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData, "{sql}: {err}");
        assert_invalid_snapshot(&store);
    }
}
