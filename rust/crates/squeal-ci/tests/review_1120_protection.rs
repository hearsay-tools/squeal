//! Inject this as squeal-ci/tests/review_1120_protection.rs. No daemon needed.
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
    // Matches take.rs: read protected, then read the map image, then enqueue begin.
    let protected = current_files(db).unwrap();
    let maps = upload.prepare(db, &protected).unwrap();
    // Between the snapshots and writer admission, a run with no runtime reads
    // becomes current. It changes no observed map bytes.
    db.execute_batch("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
        VALUES(1,'file','unit','a.test.mjs','',0,1);
        INSERT INTO known_states(worktree_id,check_id,outcome,validity)
        VALUES('w',1,'fail','current');").unwrap();
    assert!(current_files(db).unwrap()["unit"].contains("a.test.mjs"));
    let tx = db.unchecked_transaction().unwrap();
    // Correct behavior must reject/rebuild this stale plan, or omit the now
    // protected file. The candidate succeeds and adds runtime.mjs instead.
    let result = upload.begin(&tx, &protected, &maps);
    let changed = tx.prepare("SELECT 1 FROM meta WHERE key='observed.unit'")
        .unwrap().exists([]).unwrap();
    eprintln!("ROW1120 protection-race begin_ok={} observations_changed={}", result.is_ok(), changed);
    assert!(result.is_err() || !changed, "import moved a newly current local run's observed inputs");
}
