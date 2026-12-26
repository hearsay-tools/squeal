//! 032-757: periodic producer checks do not buy a new idle period.
//! On demand the saved key still needs proof from the current install.
use super::*;

fn passing(t: &Scratch, clock: Arc<AtomicI64>, quiet: bool) -> WorktreeEngine {
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write("test_sample.py", "def test_case(): assert True\n");
    let mut e = machine(t, clock);
    let b = result(&mut e, 0);
    assert_eq!(b.files[0].states[0].outcome, Outcome::Pass);
    assert_eq!(b.files[0].remote.as_deref(), Some("cmd:one"));
    if quiet {
        assert!(e.quiet().unwrap());
    }
    e
}

fn changed(t: &Scratch, e: &mut WorktreeEngine, now: u64) {
    let key = e.status().files[0].known.as_ref().unwrap().key.clone();
    let next = result(e, now);
    assert_ne!(key.as_ref(), Some(&next.files[0].key));
    assert_eq!(next.files[0].states[0].outcome, Outcome::Fail);
    assert_eq!(next.files[0].remote.as_deref(), Some("cmd:one"));
    assert!(!operations(t).contains("release"));
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_awake_machine_still_checks_the_install_without_an_edit() {
    for quiet in [false, true] {
        let t = Scratch::new("install-awake");
        let mut e = passing(&t, Arc::default(), quiet);
        fs::write(t.0.join("py-hash"), "different").unwrap();
        changed(&t, &mut e, 30_000);
        e.shutdown().unwrap();
    }
}

fn tick(e: &mut WorktreeEngine, now: u64) {
    // A no-change reconciliation need not write a revision.
    until(|| {
        assert!(pump(e, now).is_none());
        e.step(now, 1000 + now as i64).unwrap() > now + 10
    });
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_sleeping_machine_defers_the_check_until_a_request_not_its_next_tick() {
    for quiet in [false, true] {
        let t = Scratch::new("install-asleep");
        let mut e = passing(&t, Arc::default(), quiet);
        // Wait for sleep to finish, not just for the provider to log its start.
        assert!(matches!(
            e.remote().unwrap().sleep_remote().unwrap(),
            squeal_remote::machine_share::SleepOutcome::Slept { .. }
        ));
        fs::write(t.0.join("py-hash"), "different").unwrap();
        tick(&mut e, 30_000);
        assert_eq!(operations(&t), "acquire\nsleep\n");
        // Only the peer sees py-hash. A hook compares the sleeping snapshot;
        // an explicit refresh must still wake and prove the install anew.
        assert!(e.confirm_inputs(31_001).unwrap(), "quiet={quiet}");
        assert_eq!(operations(&t), "acquire\nsleep\n");
        e.retry_failed();
        e.reconcile();
        changed(&t, &mut e, 30_001);
        assert_eq!(operations(&t), "acquire\nsleep\nwake\n");
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn comparing_an_install_leaves_the_idle_deadline_alone() {
    for quiet in [false, true] {
        let t = Scratch::new("install-idle");
        let clock = Arc::new(AtomicI64::new(0));
        let mut e = passing(&t, clock.clone(), quiet);
        clock.store(500, SeqCst);
        tick(&mut e, 30_000);
        clock.store(601, SeqCst);
        until_in(4, || operations(&t).contains("sleep"));
        assert_eq!(operations(&t), "acquire\nsleep\n");
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_change_just_before_sleep_is_seen_on_refresh_before_the_next_tick() {
    let t = Scratch::new("install-last");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = passing(&t, clock.clone(), false);
    clock.store(590, SeqCst);
    fs::write(t.0.join("py-hash"), "different").unwrap();
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    // The full refresh that a checkpoint asks for. No earlier comparison,
    // watched file change or periodic poll to invalidate the old proof.
    e.retry_failed();
    e.reconcile();
    changed(&t, &mut e, 1000);
    assert_eq!(operations(&t), "acquire\nsleep\nwake\n");
    e.shutdown().unwrap();
}

fn local_python(t: &Scratch, clock: Arc<AtomicI64>) -> WorktreeEngine {
    let mut e = with_pool(t, clock.clone(), single(), |pool| {
        pool.insert("runners", array!["node-test"]);
    });
    // Bind the Node pool first. Adding pytest cannot put the local
    // install on a machine that does not take Python.
    assert_eq!(
        result(&mut e, 0).files[0].remote.as_deref(),
        Some("cmd:one")
    );
    crate::python::python(t);
    t.write("test_sample.py", "def test_sample(): assert True\n");
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["a.test.mjs"]}],"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    e.reconcile();
    until(|| {
        pump(&mut e, 1000);
        assert!(e.control().problem.is_none(), "{:?}", e.control());
        let files = e.status().files;
        files.len() == 2 && files.iter().all(|f| f.current)
    });
    clock.store(601, SeqCst);
    until_in(4, || operations(t).contains("sleep"));
    e
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_watch_still_checks_local_python_while_node_sleeps() {
    let t = Scratch::new("install-local");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = local_python(&t, clock);
    let dist = crate::python::site(&t).join("demo-1.dist-info");
    fs::create_dir(&dist).unwrap();
    fs::write(dist.join("METADATA"), "Name: demo\nVersion: 1\n").unwrap();
    let b = result(&mut e, 31_000);
    assert_eq!(b.files[0].file.project, "py");
    assert_eq!(b.files[0].remote, None);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_local_listing_does_not_answer_a_failed_node_wake() {
    let t = Scratch::new("partial-local");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = local_python(&t, clock.clone());
    fs::write(t.0.join("fail-once"), "").unwrap();
    t.write("a.test.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 2000).is_none());
        e.control().ready && !e.failed_runners().is_empty()
    });
    assert_eq!(operations(&t), "acquire\nsleep\nwake\n");
    clock.store(31_000, SeqCst);
    let b = result(&mut e, 33_000);
    assert_eq!(b.files[0].file.project, "app");
    assert_eq!(b.files[0].remote.as_deref(), Some("cmd:one"));
    assert_eq!(operations(&t), "acquire\nsleep\nwake\nwake\n");
    e.shutdown().unwrap();
}
