//! 032-557: what `status --full` reads of this worktree does not grow with the number of imports.
//! A long-used store holds hundreds of them, each with a row for every test file.

mod common;

use std::sync::mpsc;

use rusqlite::Connection;
use rusqlite::trace::{TraceEvent, TraceEventCodes};
use squeal_json::Value;
use squeal_sections::imports::read_imports;
use squeal_sections::keys::test_file_keys;
use squeal_store::{ReadOptions, StoreKind};

const FILES: usize = 6;

/// A store whose every import differs from this worktree in the same ways: files 0 and 1 have the
/// key here and no result, the others another key, an equal environment under another hash, and
/// an equal closure list.
fn store(db: &Connection, imports: usize) {
    let run = |sql: &str, params: &[&dyn rusqlite::ToSql]| {
        db.execute(sql, params)
            .unwrap_or_else(|e| panic!("{sql}: {e}"));
    };
    let descriptor = r#"{"keyFormat":20,"project":"","runnerName":"vitest","runnerVersion":"3",
        "adapterVersion":"1","nodeVersion":"v26","platform":"linux","arch":"x64",
        "installedDependencies":"d","env":{"names":[],"hash":"e"},"config":{},"files":[],"ci":false}"#;
    for hash in ["here", "there"] {
        run(
            "INSERT INTO environments VALUES (?1, ?2, 1)",
            &[&hash, &descriptor],
        );
    }
    run(
        "INSERT INTO worktree_environment_hashes VALUES ('wt', '', 'here', 1)",
        &[],
    );
    for f in 0..FILES {
        let path = format!("{f}.test.ts");
        run(
            "INSERT INTO test_files VALUES ('', ?1, '[\"a.ts\"]', 1, 'm', 1, 'wt')",
            &[&path],
        );
        run(
            "INSERT INTO main.test_file_keys VALUES ('wt', '', ?1, ?2, 1, NULL)",
            &[&path, &format!("key-{f}")],
        );
    }
    let list = squeal_keys::digest::sha256_text(r#"["a.ts"]"#)[..32].to_owned();
    let none = squeal_keys::digest::sha256_text("[]")[..32].to_owned();
    for i in 0..imports {
        let header = r#"{"squealVersion":"1","keyFormat":20,"commit":"c","dirty":false,"createdAt":1,"source":{"kind":"local"}}"#;
        let id = format!("import-{i}");
        let at = i64::try_from(i).unwrap();
        run(
            "INSERT INTO imports VALUES (?1, ?2, 'hash', ?3)",
            &[&id, &header, &at],
        );
        for f in 0..FILES {
            let key = if f < 2 {
                format!("key-{f}")
            } else {
                format!("other-{i}-{f}")
            };
            let closure = if f % 2 == 0 {
                format!("static:{list}")
            } else {
                list.clone()
            };
            run(
                "INSERT INTO import_files VALUES (?1, '', ?2, ?3, 'there', ?4, ?5)",
                &[&id, &format!("{f}.test.ts"), &key, &closure, &none],
            );
        }
    }
}

/// The status of each import, and the statements SQLite ran for them.
fn read(imports: usize) -> (Vec<Value>, Vec<String>) {
    let dir = common::TempDir::new("imports-work");
    let path = dir.path().join("store.sqlite");
    let db = common::empty(StoreKind::Main, &path);
    store(&db, imports);
    let (tx, rx) = mpsc::channel();
    let trace = |conn: &mut Connection| {
        let tx = tx.clone();
        conn.trace_v2(
            TraceEventCodes::SQLITE_TRACE_STMT,
            Some(move |event: TraceEvent<'_>| {
                if let TraceEvent::Stmt(stmt, _) = event {
                    tx.send(stmt.sql().into_owned()).unwrap();
                }
            }),
        )
        .unwrap();
    };
    let options = ReadOptions::default();
    let found = squeal_store::read_with_setup(&path, StoreKind::Main, options, trace, |s| {
        let keys = test_file_keys(s, "wt")?;
        read_imports(s, "wt", &keys, false)
    });
    (found.unwrap(), rx.try_iter().collect())
}

#[test]
fn more_imports_run_no_more_statements() {
    let (one, few) = read(1);
    let (many, more) = read(40);
    assert_eq!((one.len(), many.len()), (1, 40));
    for status in &many {
        assert_eq!(status["notCurrent"]["sameKeyKept"], 2);
        assert_eq!(status["notCurrent"]["content"], 4);
        assert_eq!(status["notCurrent"], one[0]["notCurrent"]);
    }
    assert_eq!(more.len(), few.len(), "{more:#?}");
}
