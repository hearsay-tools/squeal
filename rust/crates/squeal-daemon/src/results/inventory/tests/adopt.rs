//! 032-1130: the queued mark can precede adoption in the same inventory
//! transaction, or be left by a dead daemon before the next publication.
use super::*;
use crate::results::dormant;
use squeal_engine::outcomes::Known;

fn queued(db: &Connection) {
    db.execute_batch(
        "INSERT INTO runs VALUES ('run','peer',1,'[]',NULL,'logs',1,2,'completed');
         INSERT INTO main.test_file_keys VALUES ('root','app','x.js','k1',3,'queued');
         INSERT INTO main.test_file_keys VALUES ('peer','app','x.js','k1',3,'queued');",
    )
    .unwrap();
}

fn adopt(tx: &Transaction<'_>) -> bool {
    try_adopt(tx, Outcome::Pass, false)
}

fn try_adopt(tx: &Transaction<'_>, outcome: Outcome, tentative: bool) -> bool {
    let files = [(TestFileRef::new("app", "x.js"), known(outcome))].into();
    dormant::adopt_inventory(tx, ROOT, &files, 3, 5, tentative, &Default::default())
        .unwrap()
        .0
        .is_empty()
}

fn known(outcome: Outcome) -> Known {
    Known {
        run: Provenance {
            worktree: PEER.into(),
            run_id: "run".into(),
            revision: 1,
            commit: None,
            dirty: false,
        },
        recorded_at: 2,
        seen_at: None,
        key: Some(K.into()),
        remote: None,
        states: vec![State {
            check: Check::File,
            outcome,
            duration_ms: None,
            summary: None,
            location: None,
            fingerprint: None,
        }],
    }
}

#[test]
fn adoption_pays_the_exact_queue_only() {
    for (key, pending, accepted, after) in [
        ("k2", "queued", false, Some("queued")),
        (K, "running", true, Some("running")),
        (K, "queued", true, None),
    ] {
        let mut db = database();
        let tx = db.transaction().unwrap();
        queued(&tx);
        // The key may be withdrawn or replaced after lookup but before adoption.
        tx.execute(
            "UPDATE main.test_file_keys SET key=?,pending=? WHERE worktree_id='root'",
            (key, pending),
        )
        .unwrap();
        assert_eq!(adopt(&tx), accepted);
        assert_eq!(keys(&tx, ROOT), [row("x.js", Some(key), 3, after)]);
        assert_eq!(keys(&tx, PEER), [row("x.js", Some(K), 3, Some("queued"))]);
    }
}

#[test]
fn provisional_or_unconfirmed_answers_leave_the_queue_alone() {
    for (outcome, tentative) in [(Outcome::Fail, false), (Outcome::Pass, true)] {
        let mut db = database();
        queued(&db);
        let tx = db.transaction().unwrap();
        try_adopt(&tx, outcome, tentative);
        assert_eq!(keys(&tx, ROOT), [row("x.js", Some(K), 3, Some("queued"))]);
    }
}

#[test]
fn adoption_cannot_pay_for_a_later_edit() {
    let mut db = database();
    queued(&db);
    let tx = db.transaction().unwrap();
    assert!(adopt(&tx));
    tx.execute(
        "UPDATE main.test_file_keys SET key='new',revision=4,pending='queued' WHERE worktree_id='root'",
        [],
    )
    .unwrap();
    // The edit was published before a late writer tried the old answer again.
    assert!(!adopt(&tx));
    assert_eq!(
        keys(&tx, ROOT),
        [row("x.js", Some("new"), 4, Some("queued"))]
    );
}

#[test]
fn adoption_after_a_killed_writer_leaves_no_queue() {
    use std::{os::unix::process::ExitStatusExt, process::Command};
    const CHILD: &str = "SQUEAL_TEST_ADOPTION_WRITER";
    if let Some(path) = std::env::var_os(CHILD) {
        let mut db = Connection::open(path).unwrap();
        let sql = include_str!("../../../../../../../test/contracts/store/schema.sql");
        db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap())
            .unwrap();
        queued(&db);
        // Kill just this test subprocess after the durable queue, while the
        // adoption is still uncommitted. Neither half may survive alone.
        let tx = db.transaction().unwrap();
        assert!(adopt(&tx));
        rustix::process::kill_process(rustix::process::getpid(), rustix::process::Signal::KILL)
            .unwrap();
        unreachable!();
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "adoption_after_a_killed_writer_leaves_no_queue",
            "--nocapture",
        ])
        .env(CHILD, &path)
        .status()
        .unwrap();
    assert_eq!(status.signal(), Some(libc::SIGKILL));
    let mut db = Connection::open(path).unwrap();
    assert_eq!(keys(&db, ROOT), [row("x.js", Some(K), 3, Some("queued"))]);
    let tx = db.transaction().unwrap();
    assert!(adopt(&tx));
    tx.commit().unwrap();
    assert_eq!(keys(&db, ROOT), [row("x.js", Some(K), 3, None)]);
    let passes = "SELECT count(*) FROM known_states WHERE worktree_id='root'
        AND validity='current' AND outcome='pass'";
    assert_eq!(db.query_row(passes, [], |r| r.get::<_, i64>(0)).unwrap(), 1);
}

#[test]
fn a_retained_import_pays_only_the_exact_background_queue() {
    for (key, rev, phase, tentative, lost, expected) in [
        (K, 3, "running", false, false, Some("running")),
        ("next", 4, "queued", false, false, Some("queued")),
        (K, 4, "queued", false, false, Some("queued")),
        (K, 3, "queued", true, false, Some("queued")),
        (K, 3, "queued", false, true, Some("queued")),
        (K, 3, "queued", false, false, None),
    ] {
        let mut db = database();
        queued(&db);
        let tx = db.transaction().unwrap();
        tx.execute("INSERT INTO imports VALUES('ci','{}','hash',1)", [])
            .unwrap();
        let mut import = known(Outcome::Pass);
        import.run.worktree = "import:ci".into();
        import.run.run_id = "import:ci".into();
        let f = TestFileRef::new("app", "x.js");
        let files = [(f.clone(), import)].into();
        assert!(
            dormant::adopt(&tx, ROOT, &files, 3, 4)
                .unwrap()
                .0
                .is_empty()
        );
        tx.commit().unwrap();
        db.execute(
            "UPDATE main.test_file_keys SET key=?,revision=?,pending=? WHERE worktree_id='root'",
            (key, rev, phase),
        )
        .unwrap();
        if lost {
            db.execute("DELETE FROM imports", []).unwrap();
        }
        let tx = db.transaction().unwrap();
        // A separate request is not payable, even at this exact key.
        dormant::adopt(&tx, ROOT, &files, 3, 5).unwrap();
        assert_eq!(keys(&tx, ROOT), [row("x.js", Some(key), rev, Some(phase))]);
        // A listing captured before the import was adopted also found a hit.
        let (kept, news) =
            dormant::adopt_inventory(&tx, ROOT, &files, 3, 5, tentative, &[f].into()).unwrap();
        assert!(news.is_empty());
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].1.is_none(), lost);
        tx.commit().unwrap();
        assert_eq!(keys(&db, ROOT), [row("x.js", Some(key), rev, expected)]);
        assert_eq!(keys(&db, PEER), [row("x.js", Some(K), 3, Some("queued"))]);
    }
}
