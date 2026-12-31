//! 032-1120: a local run can commit between the reader snapshot and writer admission.
use squeal_ci::transfer::{ScratchStore, Upload, current_files};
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
    let protected = current_files(db).unwrap();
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
    assert!(current_files(db).unwrap()["unit"].contains("a.test.mjs"));
    let tx = db.unchecked_transaction().unwrap();
    assert!(!upload.begin(&tx, &protected, &maps).unwrap());
    tx.rollback().unwrap();
    // Re-read and retry. The import may proceed without moving the failure.
    let protected = current_files(db).unwrap();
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
    let protected = current_files(db).unwrap();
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
