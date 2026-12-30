//! The cut after publishing SQL rows but before the fence can expose a replay step.
use super::*;
use crate::inventory::{Delta, replay::Additions};
use squeal_json::{array, object};
use std::{os::unix::process::ExitStatusExt, path::Path, process::Command};

fn assert_empty(db: &Connection) {
    let sql = "SELECT EXISTS(SELECT 1 FROM results) OR EXISTS(SELECT 1 FROM meta
        WHERE key IN ('notes.w','dev.inventory.growth'))";
    assert!(!db.query_row(sql, [], |row| row.get::<_, bool>(0)).unwrap());
}

fn publish(db: &mut Connection, fence: &Fence) {
    let prior = fence.sample().unwrap();
    let tx = db.transaction().unwrap();
    let version = data_version(&tx);
    let delta = Delta::new(
        Some(&object! {
            "environmentObserved" => array![object!{"project"=>"app", "paths"=>array!["x"]}]
        }),
        vec![],
    )
    .unwrap();
    let mut added = Additions::default();
    let (growth, _) = delta.merge_projects(&tx, &mut added).unwrap();
    let step = added.step(growth).unwrap();
    tx.execute_batch(
        r#"INSERT INTO results(check_id,key,outcome,duration_ms,worktree_id,revision,dirty,run_id,recorded_at,last_used_at)
            VALUES (1,'key','pass',0,'w',1,0,'r',1,1);
           INSERT INTO meta VALUES ('notes.w','[{"at":1,"revision":1,"text":"not committed"}]');"#,
    ).unwrap();
    let effect = Effect::Worktree.and_taken(vec![], Some(step));
    let err = fence
        .commit(&tx, version, Some(prior.clone()), &"w".into(), effect)
        .unwrap_err();
    assert_eq!(
        err.sqlite_error_code(),
        Some(ErrorCode::ConstraintViolation)
    );
    // Before Worker can invalidate a failed job, a competing reader can take this sample.
    let observed = fence.sample().unwrap();
    assert!(observed.shared.since(growth.before, growth.after).is_err());
    assert!(Arc::ptr_eq(&prior, &observed));
}

#[test]
fn rejected_commit_never_exposes_a_replay_successor() {
    let (_tmp, scratch, store) = store();
    let mut db = store.writer(true).unwrap();
    let fence = Fence::register(&scratch, &store).unwrap().unwrap();
    db.commit_hook(Some(|| true)).unwrap();
    publish(&mut db, &fence);
    assert_empty(&store.writer(false).unwrap());
}

#[test]
fn killed_at_commit_leaves_no_result_or_note() {
    const CHILD: &str = "SQUEAL_TEST_COMMIT_CHILD";
    if let Some(root) = std::env::var_os(CHILD) {
        let scratch = Scratch::open(Path::new(&root)).unwrap();
        let store = Database::new(&scratch, StoreKind::Main).unwrap();
        let mut db = store.writer(false).unwrap();
        let fence = Fence::register(&scratch, &store).unwrap().unwrap();
        db.commit_hook(Some(|| {
            Command::new("kill")
                .args(["-9", &std::process::id().to_string()])
                .status()
                .unwrap();
            true
        }))
        .unwrap();
        publish(&mut db, &fence);
        panic!("writer survived");
    }
    let (tmp, _scratch, store) = store();
    drop(store.writer(true).unwrap());
    let status = Command::new(std::env::current_exe().unwrap())
        .arg("killed_at_commit_leaves_no_result_or_note")
        .env(CHILD, tmp.path().canonicalize().unwrap())
        .status()
        .unwrap();
    assert_eq!(status.signal(), Some(9));
    assert_empty(&store.writer(false).unwrap());
}
