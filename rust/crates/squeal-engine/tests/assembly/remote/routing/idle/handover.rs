//! 032-1108. Hold the owner and the guest separately across the handoff.
use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn listing_retries_with_the_files_added_during_test_files() {
    let t = Scratch::new("listing");
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["a.test.mjs"]}],"pytest":[{"name":"py","include":["test_*.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write("test_sample.py", "def test_case(): pass\n");
    fs::write(t.0.join("fail-py-list"), "").unwrap();
    let mut e = machine_with(
        &t,
        Arc::default(),
        object! {"files"=>array!["a.test.mjs"],"mixedPython"=>true,"listPythonTree"=>true},
    );
    until(|| pump(&mut e, 0).is_some());
    until(|| {
        pump(&mut e, 0);
        e.control().ready && !e.failed_runners().is_empty()
    });
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    let hold = hold_retry(&t, &mut e, "testFiles");
    t.write("test_more.py", "def test_more(): pass\n");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 2000).is_none());
        let ledger = e.ledger();
        ledger
            .paths()
            .lookup(b"test_more.py")
            .is_some_and(|id| ledger.record(id).is_some())
    });
    fs::remove_file(hold).unwrap();
    let mut now = 2000;
    until(|| {
        now += 25;
        let _ = pump(&mut e, now);
        e.failed_runners().is_empty()
            && e.status()
                .files
                .iter()
                .any(|f| f.file.project == "py" && f.current)
    });
    let calls = fs::read_to_string(t.0.join("calls")).unwrap();
    let (_, retry) = calls.split_once("held testFiles").unwrap();
    assert!(retry.contains("start pytest"), "{calls}");
    assert!(
        e.status()
            .files
            .iter()
            .any(|f| f.file.path == "test_more.py"),
        "{calls}"
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn replacement_export_gets_the_next_edit_without_a_third_start() {
    use squeal_remote::{daemon_lane::DaemonRemote, pool_router::WalkCut};
    let t = Scratch::new("replacement");
    t.write("n.mjs", "export default 0;");
    let mut e = on_demand(&t, Seed::default());
    e.admit_remote_wake();
    let remote = e.remote().unwrap();
    assert!(matches!(remote.settled_cut(), Some(WalkCut::Bound)));
    let DaemonRemote::Stack(router) = remote.as_ref() else {
        unreachable!()
    };
    let pool = router.remote().unwrap();
    let first = Arc::downgrade(&pool.own_lanes()[0]);
    let hold = t.0.join("hold-export");
    fs::write(&hold, "").unwrap();
    t.write("new", "missed");
    e.reconcile();
    // Stop the owner on the very step that created the next lane. It cannot
    // poll a mistaken second prepared slot until the second edit below.
    until(|| {
        pump(&mut e, 0);
        pool.own_lanes()
            .iter()
            .any(|l| !first.ptr_eq(&Arc::downgrade(l)))
    });
    // The guest has its files but setup and the runner have not started yet.
    until(|| t.0.join("exported").is_file());
    t.write("n.mjs", "export default 1;");
    e.reconcile();
    fs::remove_file(hold).unwrap();
    let b = result(&mut e, 0);
    assert_eq!(b.files[0].remote.as_deref(), Some("fake"));
    assert_eq!(b.files[0].decision, Decision::Accepted, "{b:?}");
    assert_eq!(b.files[0].states[0].outcome, Outcome::Pass, "{b:?}");
    assert_eq!(
        fs::read_to_string(t.0.join("starts"))
            .unwrap()
            .lines()
            .count(),
        2
    );
    e.shutdown().unwrap();
}
