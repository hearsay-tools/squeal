fn review_large_view(worktree: &str, key: &str) -> Inventory {
    let mut inv = view(worktree, key, "a");
    let mut ledger = Ledger::default();
    let test = ledger.intern(b"t").unwrap();
    let deps: Vec<_> = (0..180).map(|i| ledger.intern(format!("src/components/{i:03}/main-😀.ts").as_bytes()).unwrap()).collect();
    let mut imports = vec![std::sync::Arc::new(Imports { path: test, static_paths: deps.clone(), dynamic: vec![test] })];
    imports.extend(deps.iter().map(|&p| std::sync::Arc::new(Imports { path: p, static_paths: vec![p], dynamic: vec![] })));
    let packed = capture::pack(&ledger, &imports).unwrap();
    inv.projects.get_mut("app").unwrap().imports = Some(std::sync::Arc::new(Packed { hash: packed.hash.clone(), bytes: packed.bytes.clone() }));
    inv.files.get_mut(&file()).unwrap().walk = Some(std::sync::Arc::new(packed));
    inv
}

#[test]
fn review_compression_stable_store_roundtrip() {
    use std::process::Command;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let schema = include_str!("../../../../../test/contracts/store/schema.sql");
    let mut db = Connection::open(&path).unwrap();
    db.execute_batch(schema.split("-- database: code.sqlite").next().unwrap()).unwrap();
    forget();
    let tx = db.transaction().unwrap();
    review_large_view("a", "same").replace(&tx).unwrap();
    tx.commit().unwrap();
    drop(db);
    let script = std::env::var("REVIEW_NODE_SCRIPT").unwrap();
    let node = std::env::var("SQUEAL_NODE").unwrap();
    let run = |phase: &str| {
        let result = Command::new(&node).arg(&script).arg(&path).arg(phase).output().unwrap();
        println!("{}", String::from_utf8_lossy(&result.stdout));
        assert!(result.status.success(), "stable {phase}: {}", String::from_utf8_lossy(&result.stderr));
    };
    run("read-and-write");
    let mut db = Connection::open(&path).unwrap();
    let tx = db.transaction().unwrap();
    let bytes: Vec<u8> = tx.query_row("SELECT imports FROM test_file_imports WHERE key='stable'", [], |r| r.get(0)).unwrap();
    let fresh = review_large_view("b", "stable");
    let rust = &fresh.files[&file()].walk.as_ref().unwrap().bytes;
    assert_ne!(&bytes, rust, "must exercise different encoders");
    forget();
    fresh.replace(&tx).unwrap();
    assert_eq!(count(&tx, "SELECT count(*) FROM test_file_list_walks WHERE key='stable' AND list_updated_by='b'"), 1);
    let after: Vec<u8> = tx.query_row("SELECT imports FROM test_file_imports WHERE key='stable'", [], |r| r.get(0)).unwrap();
    assert_eq!(bytes, after);
    tx.commit().unwrap();
    drop(db);
    run("read-return");
    // Exact equality must not borrow a colliding key's binding. A failed
    // enclosing transaction must not teach the next connection a false proof.
    let mut db = Connection::open(&path).unwrap();
    let tx = db.transaction().unwrap();
    forget();
    view("b", "stable", "wrong").replace(&tx).unwrap();
    assert_eq!(count(&tx, "SELECT count(*) FROM test_file_list_walks"), 0);
    tx.rollback().unwrap();
    drop(db);
    let mut db = Connection::open(&path).unwrap();
    let tx = db.transaction().unwrap();
    forget();
    review_large_view("b", "stable").replace(&tx).unwrap();
    assert_eq!(count(&tx, "SELECT count(*) FROM test_file_list_walks WHERE key='stable'"), 1);
    tx.commit().unwrap();
    println!("ROW compression-store stable=0.1.812 rust_to_stable=181 stable_to_rust=181 restart=true collision_refused=true rollback_return=true stored_bytes_unchanged=true");
}
