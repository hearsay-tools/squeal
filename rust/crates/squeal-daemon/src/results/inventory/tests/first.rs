//! 032-1110. Compare both classifications starting from the same transaction,
//! including other worktrees and the side effects of the store triggers.
use super::*;
use crate::results::{apply, dormant};
use rusqlite::types::Value as Cell;

mod sequences;
mod taken;

fn rows(tx: &Transaction<'_>, sql: &str) -> Vec<Vec<Cell>> {
    let mut statement = tx.prepare(sql).unwrap();
    let n = statement.column_count();
    statement
        .query_map([], |row| (0..n).map(|i| row.get(i)).collect())
        .unwrap()
        .collect::<Result<_>>()
        .unwrap()
}

fn compare(tx: &Transaction<'_>, trace: &str) {
    // The trigger writes a fresh random nonce. Compare the transition, not
    // two independent random values. Count *all* updates including triggers.
    let nonce = || {
        tx.query_row(
            "SELECT value FROM meta WHERE key='states-marker.root'",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap()
    };
    let old = nonce();
    let image = || {
        let mut meta = rows(tx, "SELECT * FROM meta ORDER BY key");
        for row in &mut meta {
            if row[0] == Cell::Text("states-marker.root".into()) && nonce() != old {
                row[1] = Cell::Null;
            }
        }
        [
            rows(
                tx,
                "SELECT * FROM known_states ORDER BY worktree_id, check_id",
            ),
            rows(tx, "SELECT * FROM state_born ORDER BY id"),
            meta,
        ]
    };
    tx.execute_batch("SAVEPOINT whole").unwrap();
    let start = tx.total_changes();
    reclassify(tx, ROOT, &[]).unwrap();
    let count = tx.total_changes() - start;
    let expected = image();
    tx.execute_batch("ROLLBACK TO whole; RELEASE whole")
        .unwrap();
    crate::inventory::witness::clear();
    let start = tx.total_changes();
    reclassify_partial(tx, ROOT, &Default::default()).unwrap();
    for ((table, actual), expected) in ["known_states", "state_born", "meta"]
        .into_iter()
        .zip(image())
        .zip(expected)
    {
        assert_eq!(
            actual, expected,
            "first inventory diverged in {table}: {trace}"
        );
    }
    assert_eq!(tx.total_changes() - start, count, "writes: {trace}");
}

#[test]
fn a_withdrawn_key_keeps_debt_but_never_proves_a_result() {
    let mut db = database();
    seed(&db);
    let tx = db.transaction().unwrap();
    invalidate(&tx, ROOT, None).unwrap();
    // A cut group's late pass at K. Both its idle file and the queued
    // unknown must be classified even though neither can prove a key.
    apply(&tx, &late("idle.js")).unwrap();
    tx.execute(
        "UPDATE main.test_file_keys SET pending='queued' WHERE path='unkeyed.js'",
        [],
    )
    .unwrap();
    tx.execute(
        "UPDATE main.known_states SET validity='current' WHERE worktree_id=?",
        [ROOT],
    )
    .unwrap();
    compare(&tx, "withdraw, late, queued unknown");
    assert!(states(&tx, ROOT).iter().all(|(_, v, _)| v != "current"));
}

#[test]
fn every_surviving_key_needs_its_own_witness() {
    let mut db = database();
    seed(&db);
    let tx = db.transaction().unwrap();
    apply(&tx, &late("idle.js")).unwrap();
    tx.execute(
        "UPDATE main.known_states SET validity='unknown' WHERE worktree_id=?",
        [ROOT],
    )
    .unwrap();
    compare(&tx, "unverified keys beside a pass");
    assert!(
        states(&tx, ROOT)
            .iter()
            .any(|(p, v, _)| p == "idle.js" && v == "current")
    );
    tx.execute(
        "UPDATE main.known_states SET summary='foreign' WHERE worktree_id=?",
        [ROOT],
    )
    .unwrap();
    compare(&tx, "foreign writer changed the pass");
    assert!(states(&tx, ROOT).iter().all(|(_, v, _)| v != "current"));
}

fn inherit(tx: &Transaction<'_>, imported: bool, run: &str) {
    let file = TestFileRef::new("app", "idle.js");
    let mut peer = late("idle.js").with_run(run);
    peer.run.worktree = PEER.into();
    apply(tx, &peer).unwrap();
    tx.execute(
        "DELETE FROM main.known_states WHERE worktree_id=? AND check_id IN
        (SELECT id FROM checks WHERE test_path='idle.js')",
        [ROOT],
    )
    .unwrap();
    tx.execute(
        "UPDATE main.test_file_keys SET key=? WHERE worktree_id=? AND path='idle.js'",
        [K, ROOT],
    )
    .unwrap();
    let mut found = dormant::lookup(tx, ROOT, &[(file.clone(), K.into())]).unwrap();
    assert_eq!(found.len(), 1);
    if imported {
        // At adoption the import header, not a row in runs, backs the witness.
        tx.execute(
            "INSERT OR REPLACE INTO imports VALUES('ci','{}','hash',1)",
            [],
        )
        .unwrap();
        let source = &mut found.get_mut(&file).unwrap().run;
        source.worktree = "import:ci".into();
        source.run_id = source.worktree.clone();
    }
    assert!(
        dormant::adopt(tx, ROOT, &found, 4, 100)
            .unwrap()
            .0
            .is_empty()
    );
}

#[test]
fn a_shared_pass_and_an_import_must_still_have_their_evidence() {
    for imported in [false, true] {
        let mut db = database();
        seed(&db);
        let tx = db.transaction().unwrap();
        inherit(&tx, imported, "shared");
        compare(&tx, "inherited");
        assert!(
            states(&tx, ROOT)
                .iter()
                .any(|(p, v, _)| p == "idle.js" && v == "current")
        );
        tx.execute(
            if imported {
                "DELETE FROM imports"
            } else {
                "DELETE FROM runs"
            },
            [],
        )
        .unwrap();
        compare(&tx, "lost producer");
        assert!(states(&tx, ROOT).iter().all(|(_, v, _)| v != "current"));
    }
}

#[test]
fn ten_adoptions_touch_each_result_once_after_the_hour_and_only_on_a_hit() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    tx.execute(
        "INSERT INTO main.test_file_keys VALUES (?,'app','idle.js',?,3,NULL)",
        [ROOT, K],
    )
    .unwrap();
    apply(&tx, &late("idle.js")).unwrap();
    let file = TestFileRef::new("app", "idle.js");
    let used = || -> (i64, i64, i64) {
        tx.query_row(
            "SELECT min(last_used_at),max(last_used_at),max(recorded_at) FROM results",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
    };
    let hour = 50 + 3_600_000;
    for i in 0..10 {
        let peer = format!("tree{i}");
        let found = dormant::lookup(&tx, &peer, &[(file.clone(), K.into())]).unwrap();
        assert_eq!(found.len(), 1);
        // A lookup is not a hit if publication withdrew the key again.
        assert_eq!(
            dormant::adopt(&tx, &peer, &found, 4, hour + 100)
                .unwrap()
                .0
                .len(),
            1
        );
        assert_eq!(used().0, if i < 2 { 50 } else { hour + 1 });
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES (?,'app','idle.js',?,3,NULL)",
            [peer.as_str(), K],
        )
        .unwrap();
        assert!(
            dormant::adopt(&tx, &peer, &found, 4, hour + i)
                .unwrap()
                .0
                .is_empty()
        );
        let expected = if i == 0 { 50 } else { hour + 1 };
        assert_eq!(used(), (expected, expected, 50));
    }
}
