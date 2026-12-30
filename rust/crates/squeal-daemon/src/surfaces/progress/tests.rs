use super::*;
use rusqlite::params;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

const SCHEMA: &str = include_str!("../../../../squeal-code-pass/src/store/schema.sql");

fn state(db: &Connection, root: &str, id: i64, measure: &str, outcome: &str) {
    db.execute(
        "INSERT INTO states(worktree_id,check_id,measure,outcome,counted_at,blob,changed_at,
                            edited_revision,edited_at) VALUES(?,?,?,?,1,'blob',1,7,8)",
        params![root, id, measure, outcome],
    )
    .unwrap();
}

fn counts(db: &Connection, root: &str) -> (i64, i64, bool, Option<[i64; 3]>) {
    let p = Progress::code(db, root).unwrap();
    assert!(!p.problem);
    assert!(p.revision.is_none() && p.wake_at.is_none());
    (p.fail, p.unknown, p.pending, p.measures)
}

#[test]
fn code_counts_include_edited_nonpass_rows_and_ignore_other_roots() {
    for index in [true, false] {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(SCHEMA).unwrap();
        if !index {
            db.execute_batch("DROP INDEX states_non_pass").unwrap();
        }
        assert_eq!(counts(&db, "root"), (0, 0, false, Some([0; 3])));
        for (i, measure) in ["complexity", "crap", "uncovered"].into_iter().enumerate() {
            state(&db, "root", i as i64, measure, "fail");
            state(&db, "root", i as i64 + 10, measure, "unknown");
            state(&db, "root", i as i64 + 20, measure, "pass");
            state(&db, "root recount", i as i64, measure, "fail");
        }
        state(&db, "root", 30, "uncovered", "pending");
        assert_eq!(counts(&db, "root"), (3, 3, true, Some([1; 3])));
        db.execute("DELETE FROM states WHERE outcome='pending'", [])
            .unwrap();
        assert_eq!(counts(&db, "root"), (3, 3, false, Some([1; 3])));
        assert_eq!(counts(&db, "absent"), (0, 0, false, Some([0; 3])));
    }
}

#[test]
fn code_progress_keeps_the_callers_committed_snapshot() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("code.sqlite");
    let mut reader = Connection::open(&path).unwrap();
    reader.execute_batch("PRAGMA journal_mode=WAL").unwrap();
    reader.execute_batch(SCHEMA).unwrap();
    state(&reader, "root", 1, "complexity", "pass");
    let writer = Connection::open(&path).unwrap();
    let tx = reader.transaction().unwrap();
    assert_eq!(counts(&tx, "root"), (0, 0, false, Some([0; 3])));
    writer
        .execute("UPDATE states SET outcome='pending'", [])
        .unwrap();
    assert_eq!(counts(&tx, "root"), (0, 0, false, Some([0; 3])));
    tx.commit().unwrap();
    assert_eq!(counts(&reader, "root"), (0, 0, true, Some([0; 3])));
}

#[test]
fn code_progress_work_does_not_grow_with_pass_rows() {
    let mut db = Connection::open_in_memory().unwrap();
    db.execute_batch(SCHEMA).unwrap();
    state(&db, "root", 0, "complexity", "unknown");
    let steps = Arc::new(AtomicUsize::new(0));
    let counter = steps.clone();
    db.progress_handler(
        1,
        Some(move || {
            counter.fetch_add(1, Ordering::Relaxed);
            false
        }),
    )
    .unwrap();
    let expected = counts(&db, "root");
    let small = steps.load(Ordering::Relaxed);
    db.progress_handler(0, None::<fn() -> bool>).unwrap();
    db.execute_batch(
        "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<10000)
        INSERT INTO states(worktree_id,check_id,measure,outcome,counted_at,blob,changed_at)
        SELECT 'root',i,'complexity','pass',1,'blob',1 FROM n",
    )
    .unwrap();
    // The existing partial index must keep unrelated pass rows out of this read.
    let large = Arc::new(AtomicUsize::new(0));
    let counter = large.clone();
    db.progress_handler(
        1,
        Some(move || {
            counter.fetch_add(1, Ordering::Relaxed);
            false
        }),
    )
    .unwrap();
    assert_eq!(counts(&db, "root"), expected);
    db.progress_handler(0, None::<fn() -> bool>).unwrap();
    assert!(large.load(Ordering::Relaxed) <= small + 10);
}
