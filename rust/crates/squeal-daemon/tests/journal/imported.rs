//! 032-1199. An import can teach a missing file a different key.
use super::*;

fn upload(repo: &Repo, receiver: &mut Journal, key: &str) {
    receiver.enable_result_lookup();
    let db = repo.fault_db();
    let version = squeal_keys::environment::KEY_FORMAT_VERSION;
    db.execute_batch(&format!(r#"
        INSERT INTO imports VALUES('ci','{{"keyFormat":{version},"wholeSets":true}}','hash',1);
        INSERT INTO import_files VALUES('ci','app','x.test.mjs','{key}','','','');
        INSERT OR IGNORE INTO checks(kind,project,test_path,full_name,templated,first_seen_at)
            VALUES('file','app','x.test.mjs','',0,1),('test','app','x.test.mjs','works',0,1);
        INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at)
            SELECT id,'{key}','pass',1,'import:ci',0,0,'import:ci',1,1 FROM checks WHERE test_path='x.test.mjs';
    "#)).unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn import_looks_again_only_where_a_missing_key_has_a_candidate() {
    let repo = Repo::live(PASS, false);
    let peer = repo.linked();
    fs::write(peer.join("x.test.mjs"), format!("{PASS}\n// other")).unwrap();
    let mut a = repo.start("matches");
    let mut b = repo.at(&peer, "different");
    for j in [&mut a, &mut b] {
        drive(j, |j| j.engine().control().ready);
        assert!(!j.engine().status().files[0].current);
    }
    let key = stored_key(&repo, &a).unwrap();
    assert_ne!(stored_key(&repo, &b).unwrap(), key);
    upload(&repo, &mut a, &key);
    assert!(!b.refresh_shared().unwrap(), "relisted a divergent peer");
    assert!(b.engine().control().ready);
    assert!(!b.engine().status().files[0].current);
    assert!(a.refresh_shared().unwrap());
    settle(&mut a);
    assert_eq!(
        a.engine().status().files[0]
            .known
            .as_ref()
            .unwrap()
            .run
            .run_id,
        "import:ci"
    );
    a.retire().unwrap();
    b.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn import_looks_again_after_learning_a_list_before_testing_the_key() {
    let repo = Repo::live(PASS, false);
    let peer = repo.linked();
    let mut a = repo.start("receiver");
    drive(&mut a, |j| j.engine().control().ready);
    let old = stored_key(&repo, &a).unwrap();
    repo.fault_db()
        .execute(
            "INSERT OR REPLACE INTO meta VALUES('observed.app',?)",
            [r#"{"x.test.mjs":["repo.mjs"]}"#],
        )
        .unwrap();
    // The donor has the same inputs and has already seen that list.
    let mut b = repo.at(&peer, "donor");
    drive(&mut b, |j| j.engine().control().ready);
    let new = stored_key(&repo, &b).unwrap();
    assert_ne!(old, new);
    upload(&repo, &mut a, &new);
    assert!(a.refresh_shared().unwrap());
    settle(&mut a);
    let hit = a.engine().status().files.remove(0);
    assert_eq!(hit.key, new);
    assert_eq!(hit.known.unwrap().run.run_id, "import:ci");
    a.retire().unwrap();
    b.retire().unwrap();
}
