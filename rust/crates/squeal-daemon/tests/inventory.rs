//! 032-63. The real bundled host and D5 schema, independent of the writer and journal.
#[path = "inventory/fixture.rs"]
mod fixture;
use fixture::Fixture;
use squeal_daemon::inventory::{Delta, Inventory, load, stamp};
use squeal_engine::assembly::{WorktreeEngine, Write};
use squeal_store::{
    StoreKind, read,
    repos::{TestFileRef, test_file_keys},
};
use std::{
    fs,
    time::{Duration, Instant},
};

fn pending(engine: &mut WorktreeEngine) -> u64 {
    let start = Instant::now();
    loop {
        engine.step(0, 1000).unwrap();
        assert!(
            start.elapsed() < Duration::from_secs(15) && engine.control().problem.is_none(),
            "{:?}",
            engine.status()
        );
        if let Some((token, w)) = engine.pending() {
            if !matches!(w, Write::Revision(_)) {
                return token;
            }
            assert!(Inventory::capture(engine, 1000).is_err());
            assert!(Delta::capture(engine).is_err());
            engine.ack(token).unwrap();
        }
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn publish(fixture: &Fixture, mut engine: WorktreeEngine) -> (String, Vec<TestFileRef>) {
    let token = pending(&mut engine);
    let view = Inventory::capture(&engine, 1000).unwrap();
    let delta = Delta::capture(&engine).unwrap();
    let mut db = fixture.open();
    let tx = db.transaction().unwrap();
    let prior = view.replace(&tx).unwrap();
    delta.merge(&tx).unwrap();
    tx.rollback().unwrap();
    let tx = db.transaction().unwrap();
    let removed = view.replace(&tx).unwrap();
    assert_eq!(removed, prior);
    let growth = delta.merge(&tx).unwrap();
    assert_eq!(growth.before, growth.after);
    tx.commit().unwrap();
    engine.ack(token).unwrap();
    assert!(Inventory::capture(&engine, 1000).is_err());
    let root = engine.worktree().to_owned();
    engine.shutdown().unwrap();
    (root, removed)
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn linked_roots_rekey_and_delist_without_destroying_peer_walks() {
    let f = Fixture::new(
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "inputs":["*.txt"], "observe":{"runtimeInputs":false},
        "runtimeFiles":[{"project":"app","tests":["a.test.mjs"],"paths":["runtime"],"createdByRun":true}],
        "coverage":{"enabled":false}
    }"#,
        "import './module.mjs';",
    );
    let db = f.open();
    db.execute_batch(
        r#"INSERT INTO meta(key,value) VALUES
      ('observedStartup.app','["startup.mjs"]'),
      ('globListings.app','{"module.mjs":["./","nested/"]}');"#,
    )
    .unwrap();
    let (a, none) = publish(&f, f.start(&f.root, "SQUEAL_NODE", "first"));
    assert!(none.is_empty());
    let keys = |id: &str| {
        read(
            &f.scratch.database(StoreKind::Main).unwrap(),
            StoreKind::Main,
            |s| test_file_keys(s, id),
        )
        .unwrap()
    };
    let unknown = keys(&a);
    assert_eq!(unknown.len(), 1);
    assert_eq!(
        unknown[0].key, None,
        "an unmade runtime file cannot be a hit"
    );
    assert_eq!(unknown[0].pending, None);
    let count = |sql| db.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(count("SELECT count(*) FROM test_file_list_walks"), 0);
    for root in [&f.root, &f.peer] {
        fs::write(root.join("runtime"), "made").unwrap();
    }
    let key = |id: &str| keys(id)[0].key.clone().unwrap();
    publish(&f, f.start(&f.root, "SQUEAL_NODE", "made"));
    let first = key(&a);
    let (b, none) = publish(&f, f.start(&f.peer, "SQUEAL_PEER_NODE", "other"));
    assert!(none.is_empty());
    let b_key = key(&b);
    assert_ne!(a, b);
    assert_ne!(first, b_key);
    let list: String = db
        .query_row(
            "SELECT closure_paths FROM test_files WHERE updated_by=? AND complete=0
         AND method='static imports plus declared inputs'",
            [&b],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        list,
        r#"["./","a.test.mjs","input.txt","module.mjs","nested/"]"#
    );
    assert_eq!(
        count(
            "SELECT count(DISTINCT json_extract(e.descriptor,'$.nodeVersion'))
             FROM worktree_environment_hashes h JOIN environments e USING(hash)
             WHERE instr(e.descriptor,'startup.mjs') > 0"
        ),
        2
    );
    fs::remove_file(f.root.join("runtime")).unwrap();
    publish(&f, f.start(&f.root, "SQUEAL_NODE", "unmade"));
    assert_eq!(keys(&a)[0].key, None, "withdraw the previous usable key");
    assert_eq!(key(&b), b_key);
    fs::write(f.root.join("runtime"), "made").unwrap();
    fs::write(f.root.join("module.mjs"), "export default 3;").unwrap();
    assert!(
        publish(&f, f.start(&f.root, "SQUEAL_NODE", "changed"))
            .1
            .is_empty()
    );
    assert_ne!(first, key(&a));
    fs::remove_file(f.root.join("a.test.mjs")).unwrap();
    let (_, removed) = publish(&f, f.start(&f.root, "SQUEAL_NODE", "removed"));
    assert_eq!(removed, [TestFileRef::new("app", "a.test.mjs")]);
    assert!(keys(&a).is_empty());
    assert_eq!(key(&b), b_key);
    assert_eq!(count("SELECT count(*) FROM test_files"), 1);
    assert_eq!(
        count("SELECT count(*) FROM test_file_imports JOIN test_file_keys USING(project,path,key)"),
        1
    );
    assert_eq!(count("SELECT count(*) FROM results"), 0);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn real_run_learned_at_inventory_and_results_restarts_with_the_same_key() {
    let f = Fixture::new(
        r#"{
      "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
      "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}
    }"#,
        "import test from 'node:test'; test('dynamic',async()=>{const name='module';await import('./'+name+'.mjs')});",
    );
    let mut engine = f.start(&f.root, "SQUEAL_NODE", "fresh");
    let mut db = f.open();
    for results in [false, false, true] {
        let token = pending(&mut engine);
        let delta = Delta::capture(&engine).unwrap();
        assert_eq!(
            matches!(engine.pending().unwrap().1, Write::Results(_)),
            results
        );
        if results {
            assert!(engine.learned().is_some());
        }
        let view = (!results).then(|| Inventory::capture(&engine, 1000).unwrap());
        let tx = db.transaction().unwrap();
        if let Some(view) = view {
            view.replace(&tx).unwrap();
        }
        let growth = delta.merge(&tx).unwrap();
        if results {
            assert_eq!(growth.before, 1);
            assert_eq!(growth.after, 1);
        }
        tx.commit().unwrap();
        engine.ack(token).unwrap();
    }
    let key = engine.status().files[0].key.clone();
    engine.shutdown().unwrap();
    let tx = db.transaction().unwrap();
    assert_eq!(stamp(&tx).unwrap(), 1);
    let observed = load(&tx).unwrap().observed.unwrap();
    assert!(
        observed["observed"][0]["paths"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p == &"module.mjs")
    );
    tx.commit().unwrap();
    let mut restarted = f.start(&f.root, "SQUEAL_NODE", "restart");
    let id = pending(&mut restarted);
    restarted.ack(id).unwrap();
    assert_eq!(restarted.status().files[0].key, key);
    assert!(!restarted.status().files[0].current);
    restarted.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn environment_walk_stores_runner_then_new_startup_files_like_typescript() {
    let f = Fixture::new(
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"],"argv":["--import","./startup.mjs"]}],
        "coverage":{"enabled":false}
    }"#,
        "",
    );
    let db = f.open();
    db.execute(
        "INSERT INTO meta(key,value) VALUES ('observedStartup.app',?)",
        [r#"["startup.mjs","module.mjs","input.txt"]"#],
    )
    .unwrap();
    publish(&f, f.start(&f.root, "SQUEAL_NODE", "order"));
    let stored: String = db
        .query_row(
            "SELECT files FROM environment_walks WHERE project='app'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    // Pinned from WorktreeKeys.setEnvironments -> recordImportGraph on the D5 schema.
    assert_eq!(stored, r#"["startup.mjs","input.txt","module.mjs"]"#);
}

#[path = "inventory/recursive.rs"]
mod recursive;
