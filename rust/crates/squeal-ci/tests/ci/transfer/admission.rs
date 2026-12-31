//! 032-1120: a local run can commit between the reader snapshot and writer admission.
use rusqlite::{
    Connection,
    hooks::{AuthAction, AuthContext, Authorization},
};
use squeal_ci::transfer::{ImportOptions, Rekeying, ScratchStore, Upload, import_at};
use squeal_json::{array, object};

#[test]
fn a_run_committed_between_snapshot_and_import_stays_protected() {
    let scratch = ScratchStore::new().unwrap();
    let db = scratch.connection();
    let bundle = object! {
        "header" => object! {"keyFormat"=>21},
        "testFiles" => array![object! {
            "project"=>"unit", "path"=>"a.test.mjs",
            "observed"=>object! {"observed"=>array!["runtime.mjs"]}
        }],
        "observedStartup"=>array![],
        "environments"=>array![],
        "results"=>array![]
    };
    let upload = Upload::new(bundle, "h".into(), "imp".into(), 10).unwrap();
    let protected = upload.protected(db).unwrap();
    let maps = upload.prepare(db, &protected).unwrap();
    // Between the snapshots and writer admission, a run with no runtime reads
    // becomes current. It changes no observed map bytes.
    db.execute_batch(
        "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
        VALUES(1,'file','unit','a.test.mjs','',0,1);
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
        VALUES('w',1,'fail','current');",
    )
    .unwrap();
    assert!(upload.protected(db).unwrap()["unit"].contains("a.test.mjs"));
    let tx = db.unchecked_transaction().unwrap();
    assert!(!upload.begin(&tx, &protected, &maps).unwrap());
    tx.rollback().unwrap();
    // Re-read and retry. The import may proceed without moving the failure.
    let protected = upload.protected(db).unwrap();
    let maps = upload.prepare(db, &protected).unwrap();
    let tx = db.unchecked_transaction().unwrap();
    assert!(upload.begin(&tx, &protected, &maps).unwrap());
    assert!(
        !tx.prepare("SELECT 1 FROM meta WHERE key='observed.unit'")
            .unwrap()
            .exists([])
            .unwrap()
    );
}

#[test]
fn a_changed_map_declines_the_whole_plan_before_placing_any_rows() {
    let scratch = ScratchStore::new().unwrap();
    let db = scratch.connection();
    let bundle = object! {
        "header" => object! {"keyFormat"=>21},
        "testFiles" => array![object! {
            "project"=>"unit", "path"=>"a.test.mjs",
            "observed"=>object! {"observed"=>array!["runtime.mjs"],"observedDirect"=>array!["runtime.mjs"]}
        }],
        "observedStartup"=>array![], "environments"=>array![], "results"=>array![]
    };
    let upload = Upload::new(bundle, "h".into(), "imp".into(), 10).unwrap();
    let protected = upload.protected(db).unwrap();
    let maps = upload.prepare(db, &protected).unwrap();
    db.execute_batch(r#"INSERT INTO meta(key,value) VALUES ('observedDirect.unit','{"b.test.mjs":["local.mjs"]}')"#).unwrap();
    let tx = db.unchecked_transaction().unwrap();
    assert!(!upload.begin(&tx, &protected, &maps).unwrap());
    assert!(
        !tx.prepare("SELECT 1 FROM meta WHERE key IN ('observed.unit','importing:imp')")
            .unwrap()
            .exists([])
            .unwrap()
    );
    tx.rollback().unwrap();
    let maps = upload.prepare(db, &protected).unwrap();
    let tx = db.unchecked_transaction().unwrap();
    assert!(upload.begin(&tx, &protected, &maps).unwrap());
    let raw: String = tx
        .query_row(
            "SELECT value FROM meta WHERE key='observedDirect.unit'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        raw,
        r#"{"a.test.mjs":["runtime.mjs"],"b.test.mjs":["local.mjs"]}"#
    );
}

/// 032-1261. Only the files of the export are asked for. Every state of the
/// clone counts for them: a failure, and one of a worktree that no longer is
/// registered.
#[test]
fn the_files_of_the_export_are_protected_by_a_current_state_of_any_worktree() {
    let scratch = ScratchStore::new().unwrap();
    let db = scratch.connection();
    db.execute_batch(
        "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES
           (1,'file','unit','stale.mjs','',0,1),(2,'file','unit','current.mjs','',0,1),
           (3,'test','unit','current.mjs','t',0,1),(4,'file','web','stale.mjs','',0,1),
           (5,'file','unit','other.mjs','',0,1),(6,'file','unit','pending.mjs','',0,1);
         INSERT INTO main.known_states(worktree_id,check_id,outcome,validity) VALUES
           ('a',1,'pass','stale'),('b',1,'pass','stale'),('a',2,'pass','stale'),
           ('a',4,'pass','current'),('b',5,'pass','current'),('b',6,'pass','pending'),
           ('c',3,'fail','current');",
    )
    .unwrap();
    let file = |project: &str, path: &str| {
        object! {
            "project"=>project, "path"=>path,
            "observed"=>object! {"observed"=>array!["runtime.mjs"]}
        }
    };
    let names = ["stale.mjs", "current.mjs", "pending.mjs", "new.mjs"];
    let files: Vec<_> = names.iter().map(|p| file("unit", p)).collect();
    let bundle = object! {
        "header" => object! {"keyFormat"=>21}, "testFiles" => files,
        "observedStartup"=>array![
            object! {"project"=>"unit", "paths"=>array!["setup.mjs"]},
            object! {"project"=>"new", "paths"=>array!["setup.mjs"]}
        ],
        "environments"=>array![], "results"=>array![]
    };
    let upload = Upload::new(bundle, "h".into(), "imp".into(), 10).unwrap();
    let protected = upload.protected(db).unwrap();
    assert_eq!(protected.len(), 1, "{protected:?}");
    assert_eq!(protected["unit"], ["current.mjs".to_owned()].into());
    let maps = upload.prepare(db, &protected).unwrap();
    // A result of another file is no reason to plan again. One of these is.
    db.execute_batch("UPDATE main.known_states SET validity='current' WHERE check_id=4")
        .unwrap();
    db.execute_batch("INSERT INTO main.known_states(worktree_id,check_id,outcome,validity) VALUES('d',5,'pass','current')").unwrap();
    let tx = db.unchecked_transaction().unwrap();
    assert!(upload.begin(&tx, &protected, &maps).unwrap());
    let meta = |key: &str| {
        let sql = "SELECT value FROM meta WHERE key=?";
        tx.query_row(sql, [key], |r| r.get::<_, String>(0)).ok()
    };
    let map = meta("observed.unit").unwrap();
    assert!(map.contains("stale.mjs") && map.contains("pending.mjs") && map.contains("new.mjs"));
    assert!(!map.contains("current.mjs"), "{map}");
    // A project with any current state keeps its startup files as they are.
    assert_eq!(meta("observedStartup.unit"), None);
    assert_eq!(meta("observedStartup.new").unwrap(), r#"["setup.mjs"]"#);
    tx.rollback().unwrap();
    db.execute_batch(
        "UPDATE main.known_states SET validity='current' WHERE check_id=1 AND worktree_id='b'",
    )
    .unwrap();
    let tx = db.unchecked_transaction().unwrap();
    assert!(!upload.begin(&tx, &protected, &maps).unwrap());
}

/// 032-1256 and 032-1261. A new file has made every key of the worktree unproven,
/// and its rows wait for the listing. An import meanwhile moves no key of them, so
/// the failure is there again after it. Until then nobody takes it for proven.
#[test]
fn an_import_leaves_the_failures_of_a_worktree_that_waits_for_its_listing() {
    let scratch = ScratchStore::new().unwrap();
    let db = scratch.connection();
    squeal_store::withdrawn::hide(db, false).unwrap();
    db.execute_batch(
        "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
           VALUES(1,'file','unit','a.test.mjs','',0,1);
         INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
           VALUES('w',1,'fail','current');",
    )
    .unwrap();
    let tx = db.unchecked_transaction().unwrap();
    assert!(squeal_store::withdrawn::withdraw(&tx, "w").unwrap());
    tx.commit().unwrap();
    let state = || {
        let sql = "SELECT outcome||' '||validity FROM known_states WHERE worktree_id='w'";
        db.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap()
    };
    assert_eq!(state(), "fail stale");
    let bundle = object! {
        "header" => object! {"keyFormat"=>21},
        "testFiles" => array![object! {
            "project"=>"unit", "path"=>"a.test.mjs",
            "observed"=>object! {"observed"=>array!["runtime.mjs"]}
        }],
        "observedStartup"=>array![object! {"project"=>"unit", "paths"=>array!["setup.mjs"]}],
        "environments"=>array![], "results"=>array![]
    };
    let upload = Upload::new(bundle, "h".into(), "imp".into(), 10).unwrap();
    let protected = upload.protected(db).unwrap();
    assert_eq!(protected["unit"], ["a.test.mjs".to_owned()].into());
    let maps = upload.prepare(db, &protected).unwrap();
    let tx = db.unchecked_transaction().unwrap();
    assert!(upload.begin(&tx, &protected, &maps).unwrap());
    tx.commit().unwrap();
    let moved = "SELECT 1 FROM meta WHERE key IN ('observed.unit','observedStartup.unit')";
    assert!(!db.prepare(moved).unwrap().exists([]).unwrap());
    assert_eq!(state(), "fail stale");
    let tx = db.unchecked_transaction().unwrap();
    assert!(squeal_store::withdrawn::end(&tx, "w").unwrap());
    tx.commit().unwrap();
    assert_eq!(state(), "fail current");
}

/// 032-1261. One worktree's failure gets stale in the moment in which another
/// one publishes the same failure, both after the list of worktrees was read. At
/// no moment was the file without a current state.
#[test]
fn a_state_that_moves_to_another_worktree_during_the_read_still_protects() {
    let dir = tempfile::tempdir().unwrap();
    // The store is not opened through a link, which the folder is on macOS.
    let root = dir.path().canonicalize().unwrap();
    let path = root.join("store.sqlite");
    let bundle = |files: squeal_json::Value| {
        object! {
            "format"=>"squeal-results/1", "header" => super::header(&"a".repeat(40)),
            "testFiles" => files, "observedStartup"=>array![], "environments"=>array![],
            "results"=>array![]
        }
    };
    let options = ImportOptions {
        import_id: "empty",
        file_hash: "h",
        now: 1,
        dry_run: false,
    };
    let here = Rekeying::new("w", &root, None);
    import_at(&path, &bundle(array![]), options, &here).unwrap();
    let peer = Connection::open(&path).unwrap();
    peer.execute_batch(
        "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
           VALUES(1,'file','unit','a.test.mjs','',0,1);
         INSERT INTO known_states(worktree_id,check_id,outcome,validity)
           VALUES('a',1,'fail','current');",
    )
    .unwrap();
    // The statement that reads the states is prepared after the worktrees are read.
    let mut db = Connection::open(&path).unwrap();
    let (moved, seen) = std::sync::mpsc::channel();
    let mut peer = Some(peer);
    db.authorizer(Some(move |ctx: AuthContext<'_>| {
        if let AuthAction::Read { table_name, .. } = ctx.action
            && table_name == "checks"
            && let Some(peer) = peer.take()
        {
            let sql = "INSERT INTO known_states(worktree_id,check_id,outcome,validity)
                         VALUES('b',1,'fail','current');
                       UPDATE known_states SET validity='stale' WHERE worktree_id='a';";
            moved.send(peer.execute_batch(sql)).unwrap();
        }
        Authorization::Allow
    }))
    .unwrap();
    let files = array![object! {
        "project"=>"unit", "path"=>"a.test.mjs",
        "observed"=>object! {"observed"=>array!["runtime.mjs"]}
    }];
    let upload = Upload::new(bundle(files), "h".into(), "imp".into(), 10).unwrap();
    let protected = upload.protected(&db).unwrap();
    seen.try_recv().unwrap().unwrap();
    assert!(protected.contains_key("unit"), "{protected:?}");
    assert!(db.is_autocommit(), "the read ended");
    assert!(upload.protected(&db).unwrap()["unit"].contains("a.test.mjs"));
}
