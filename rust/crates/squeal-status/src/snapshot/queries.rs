//! Count executed statements with their bound worktree ids, not calls to a Rust helper.

#[path = "../../tests/common/mod.rs"]
mod common;

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::sync::mpsc;

use rusqlite::trace::{TraceEvent, TraceEventCodes};
use rusqlite::{Connection, ffi};
use squeal_store::repos::wait_consumer;
use squeal_store::{ReadOptions, StoreKind};

use super::*;

fn assert_worktree_load(sql: &[String], wt: &str) {
    let id = format!("'{wt}'");
    let states: Vec<_> = sql
        .iter()
        .filter(|q| q.contains("FROM known_states") && q.contains(&id))
        .collect();
    assert_eq!(states.len(), 2, "{wt}: {states:#?}");
    assert!(states[0].contains("GROUP BY"));
    assert!(states[1].contains("s.validity = 'unknown'"));

    // Exclude the claimant join and its point lookup in the peer.
    let keys: Vec<_> = sql
        .iter()
        .filter(|q| {
            q.contains("test_file_keys")
                && q.contains(&id)
                && !q.contains("JOIN")
                && !q.contains("AND project =")
        })
        .collect();
    assert_eq!(keys.len(), 1, "{wt}: {keys:#?}");
    assert!(keys[0].contains("ORDER BY project, path"));
}

fn write_unknown(db: &Connection, wt: &str, holder: &str) {
    db.execute(
        "INSERT INTO revisions VALUES (?1, 2, 1, NULL, 0, 'watch', '[]')",
        [wt],
    )
    .unwrap();
    db.execute_batch(
        "INSERT INTO checks VALUES (1, 'test', '', 'other.ts', 'test', NULL, NULL, NULL, 0, 0)",
    )
    .unwrap();
    db.execute(
        "INSERT INTO test_file_keys VALUES
         (?1, '', 'other.ts', 'other', 2, NULL),
         (?1, '', 'shared.ts', 'shared', 2, NULL),
         (?2, '', 'shared.ts', 'shared', 1, 'running')",
        [wt, holder],
    )
    .unwrap();
    db.execute(
        "INSERT INTO known_states(worktree_id, check_id, outcome, validity, summary)
         VALUES (?1, 1, 'unknown', 'unknown', 'second attempt')",
        [wt],
    )
    .unwrap();
}

#[test]
fn one_state_and_key_load_per_worktree_per_attempt() {
    let dir = std::env::temp_dir().join(format!("squeal-status-queries-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let root = dir.canonicalize().unwrap();
    let peer = root.join("peer");
    fs::create_dir(&peer).unwrap();
    let common = root.join(".git");
    let paths = StorePaths::of(&common);
    fs::create_dir_all(&paths.dir).unwrap();
    let db = Connection::open(&paths.store).unwrap();
    db.execute_batch("PRAGMA journal_mode=WAL").unwrap();
    let schema = include_str!("../../../../../test/contracts/store/schema.sql");
    db.execute_batch(schema.split_once("-- database: code.sqlite").unwrap().0)
        .unwrap();
    common::waiting(&db, &root, &common);
    common::waiting(&db, &peer, &common);
    let wt = worktree_id_for(&root).unwrap();
    let holder = worktree_id_for(&peer).unwrap();
    common::config(&root.join("config"), "user");
    let lock = common::hold(&root.join("run/squeal"), &holder, std::process::id());
    let host_env = HostEnv {
        xdg_config_home: Some(root.join("config").display().to_string()),
        xdg_runtime_dir: Some(root.join("run").display().to_string()),
        home: None,
    };
    let reads = Reads {
        root: &root,
        common_dir: &common,
        host_env: &host_env,
        uid: root.metadata().unwrap().uid(),
        now: 100.0,
        wall_ms: 100.0,
        shell: &wait_consumer(|_| None),
        collation: &Collation::from_env(|_| None),
        policies: &Policies::default(),
        fingerprint: &crate::fingerprint_rules(&|_| None),
        version: "v",
        imports: ImportsDetail::Newest,
    };
    let (tx, rx) = mpsc::channel();
    let trace = |conn: &mut Connection| {
        let tx = tx.clone();
        conn.trace_v2(
            TraceEventCodes::SQLITE_TRACE_STMT,
            Some(move |event: TraceEvent<'_>| {
                if let TraceEvent::Stmt(stmt, _) = event {
                    tx.send(stmt.expanded_sql().unwrap()).unwrap();
                }
            }),
        )
        .unwrap();
    };
    let mut attempts = 0;
    let result = squeal_store::read_with_setup(
        &paths.store,
        StoreKind::Main,
        ReadOptions::default(),
        trace,
        |s| {
            attempts += 1;
            let status = Value::Object(
                snapshot(s, &reads, Source::Live(&crate::Daemon::default()))?
                    .unwrap()
                    .fields,
            );
            let sql: Vec<_> = rx.try_iter().collect();
            assert_worktree_load(&sql, &wt);
            assert_worktree_load(&sql, &holder);
            assert_eq!(
                status["slowSlot"]["holders"].as_array().unwrap()[0]["pending"],
                1
            );
            // Before the peer load the header has finished. Later sections (notes and
            // unknown-file reasons) have their own, independent metadata queries.
            let through_header = sql.iter().take_while(|q| !q.contains(&holder));
            for table in ["worktrees", "revisions"] {
                let from = format!("FROM \"{table}\"");
                let count = through_header.clone().filter(|q| q.contains(&from)).count();
                assert_eq!(count, 1, "{table} reads through the header");
            }
            if attempts == 1 {
                assert_eq!(status["revision"], 0);
                assert!(status.get("unknownTestFiles").is_none());
                // Write while the reader still sees its old snapshot. Force the real retry loop.
                write_unknown(&db, &wt, &holder);
                let busy = ffi::Error::new(ffi::SQLITE_BUSY);
                return Err(s.error(rusqlite::Error::SqliteFailure(busy, None)));
            }
            assert!(
                sql.iter()
                    .any(|q| q.contains("FROM test_file_keys k JOIN worktrees")
                        && q.contains("k.key = 'shared'")
                        && q.contains(&format!("k.worktree_id <> '{wt}'")))
            );
            assert!(sql.iter().any(|q| q.contains("FROM test_file_keys")
                && q.contains(&format!("worktree_id = '{holder}'"))
                && q.contains("path = 'shared.ts'")));
            Ok(status)
        },
    )
    .unwrap();
    assert_eq!(attempts, 2);
    assert_eq!(result["revision"], 2);
    assert_eq!(result["counts"]["unknown"], 1);
    let files = result["unknownTestFiles"]["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0]["reason"], "second attempt");
    assert_eq!(
        files[1]["reason"],
        format!("{}'s daemon is running its key", peer.display()).as_str()
    );
    drop((lock, db));
    fs::remove_dir_all(dir).unwrap();
}
