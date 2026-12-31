//! 032-1133: size is a backstop, not permission to age live results.
use super::*;
use rusqlite::Connection;

fn fixture() -> (Fixture, Connection) {
    let f = Fixture::new();
    let db = open(&f, Main);
    let sql =
        "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES ('m',?,'/c',1,1)";
    db.execute(sql, [f.settings.root.to_str().unwrap()])
        .unwrap();
    let now = hooks::now().ok().unwrap();
    let add = "INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at) VALUES (1,?,'pass',1,?,1,0,'r',?,?)";
    for (key, tree, used) in [
        ("main", "m", 0),
        ("cold", "other", 1),
        ("warm", "other", 2),
        ("live", "other", 0),
    ] {
        db.execute(add, (key, tree, now, used)).unwrap();
    }
    db.execute(
        "INSERT INTO main.test_file_keys VALUES ('m','p','x','live',1,NULL)",
        [],
    )
    .unwrap();
    (f, db)
}

fn keys(db: &Connection) -> String {
    db.query_row(
        "SELECT group_concat(key,',' ORDER BY key) FROM results",
        [],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn no_cap_by_default_and_an_impossible_cap_still_keeps_a_live_key() {
    let (f, db) = fixture();
    let mut cleaner = Cleaner::new(&f.service);
    cleaner.age().unwrap();
    assert_eq!(keys(&db), "cold,live,main,warm");
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"store":{"maxSizeMb":0.001}}"#,
    )
    .unwrap();
    cleaner.age().unwrap();
    assert_eq!(keys(&db), "live");
}

#[test]
fn a_whole_set_leaves_by_its_last_use_before_the_newest_main_and_frees_pages() {
    let (f, db) = fixture();
    let sql = "INSERT INTO results SELECT i,'cold','fail',1,NULL,NULL,NULL,NULL,'text','other',1,NULL,0,'r',?1,1 FROM
        (WITH RECURSIVE n(i) AS (SELECT 2 UNION ALL SELECT i+1 FROM n WHERE i<42) SELECT i FROM n)";
    db.execute(sql, [hooks::now().ok().unwrap()]).unwrap();
    db.execute(
        "INSERT INTO failure_texts VALUES ('text',hex(zeroblob(128000)),'[]')",
        [],
    )
    .unwrap();
    let pages = || {
        db.query_row("PRAGMA page_count", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    let before = pages();
    let used: i64 = db
        .query_row(
            "SELECT (page_count-freelist_count)*page_size
         FROM pragma_page_count,pragma_freelist_count,pragma_page_size",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let cap = (used - 65536) as f64 / 1048576.;
    fs::write(
        f.settings.root.join("squeal.config.json"),
        format!(r#"{{"store":{{"maxSizeMb":{cap}}}}}"#),
    )
    .unwrap();
    Cleaner::new(&f.service).age().unwrap();
    assert_eq!(keys(&db), "live,main,warm");
    assert_eq!(
        db.query_row("SELECT count(*) FROM failure_texts", [], |r| r
            .get::<_, i64>(0)),
        Ok(0)
    );
    assert!(pages() < before);
    assert_eq!(
        db.query_row("PRAGMA freelist_count", [], |r| r.get::<_, i64>(0)),
        Ok(0)
    );
}

#[test]
fn a_claim_or_touch_since_selection_prevents_eviction() {
    let (f, mut db) = fixture();
    let tx = db.transaction().unwrap();
    let (_, due) = size::page(&tx, UNPROTECTED, (i64::MIN, i64::MIN), 512).unwrap();
    assert_eq!(
        due.iter().map(|(_, k)| k.as_str()).collect::<Vec<_>>(),
        ["cold", "warm"]
    );
    tx.commit().unwrap();
    let peer = open(&f, Main);
    peer.execute(
        "INSERT INTO main.test_file_keys VALUES ('m','p','new','cold',1,NULL)",
        [],
    )
    .unwrap();
    peer.execute("UPDATE results SET last_used_at=3 WHERE key='warm'", [])
        .unwrap();
    let tx = db.transaction().unwrap();
    size::take(&tx, UNPROTECTED, &due, 1, &HashSet::new()).unwrap();
    tx.commit().unwrap();
    assert_eq!(keys(&db), "cold,live,main,warm");
}

#[test]
fn a_large_timestamp_tie_seeks_past_the_previous_page() {
    let (_f, db) = fixture();
    db.execute("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<4000)
        INSERT INTO results SELECT i,'k'||i,'pass',1,NULL,NULL,NULL,NULL,NULL,'other',1,NULL,0,'r',3,3 FROM n",[]).unwrap();
    let mut q = db.prepare(size::TIED).unwrap();
    assert_eq!(q.query_row((3, 3999, 1), |r| r.get::<_, i64>(1)), Ok(4000));
    let steps = q.get_status(rusqlite::StatementStatus::VmStep);
    assert!(steps < 100, "{steps} steps");
}

#[test]
fn a_larger_explicit_limit_in_another_tree_wins() {
    let (f, db) = fixture();
    let peer = tempfile::tempdir().unwrap();
    db.execute(
        "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES ('peer',?,'/c',0,1)",
        [peer.path().to_str().unwrap()],
    ).unwrap();
    for (tree, mb) in [(f.settings.root.as_path(), 2), (peer.path(), 3)] {
        fs::write(
            tree.join("squeal.config.json"),
            format!(r#"{{"store":{{"maxSizeMb":{mb}}}}}"#),
        )
        .unwrap();
    }
    let cleaner = Cleaner::new(&f.service);
    assert_eq!(
        size::limits(&cleaner).unwrap().unwrap().1,
        Some(3 * 1048576)
    );
}

#[test]
fn a_busy_page_stops_after_at_most_32_single_row_keys() {
    let (_f, mut db) = fixture();
    db.execute("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<80)
        INSERT INTO results SELECT i,'k'||i,'pass',1,NULL,NULL,NULL,NULL,NULL,'other',1,NULL,0,'r',3,3 FROM n",[]).unwrap();
    let tx = db.transaction().unwrap();
    let (_, due) = size::page(&tx, UNPROTECTED, (i64::MIN, i64::MIN), 512).unwrap();
    assert_eq!(due.len(), 82);
    let (done, met) = size::take(&tx, UNPROTECTED, &due, 1, &HashSet::new()).unwrap();
    assert!(!met);
    assert!((1..=32).contains(&done));
    assert_eq!(
        tx.query_row("SELECT count(*) FROM results", [], |r| r.get::<_, i64>(0)),
        Ok(84 - done as i64)
    );
}
