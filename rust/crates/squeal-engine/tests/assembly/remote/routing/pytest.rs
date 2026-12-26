use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_unreachable_pytest_does_not_cost_another_runner_its_runs() {
    let t = Scratch::new("unplanned");
    t.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"pytest":[{"name":"py","python":"./forbidden","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write("test_sample.py", "def test_case(): assert False\n");
    script(
        &t.0.join("repo/forbidden"),
        ": > \"$HOME/local-python\";exit 1",
    );
    let Value::Object(mut entry) = lane("down", "not-run") else {
        unreachable!()
    };
    entry.insert("runners", array!["pytest"]);
    let mut e = setup(&t, entry.into(), single());
    e.wake_remote(true).unwrap();
    for now in [0, 2000] {
        if now > 0 {
            t.write("n.mjs", "export default 2;");
            e.reconcile();
        }
        let b = result(&mut e, now);
        assert_eq!(b.files[0].decision, Decision::Accepted);
        assert_eq!(
            b.files[0].states[0].outcome,
            if now == 0 {
                Outcome::Pass
            } else {
                Outcome::Fail
            }
        );
        assert!(e.withheld().covers("py"));
        assert!(!e.withheld().covers("app"));
        assert!(!t.0.join("local-python").exists());
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn pytest_remote_and_offline_never_start_local_python() {
    for target in ["box", "down"] {
        let t = Scratch::new(target);
        t.write("squeal.config.json",r#"{"pytest":[{"name":"py","python":"./forbidden","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
        t.write("test_sample.py", "def test_case(): assert False\n");
        script(
            &t.0.join("repo/forbidden"),
            ": > \"$HOME/local-python\";exit 1",
        );
        let mut e = setup(
            &t,
            lane(target, "not-run"),
            object! {"files"=>array!["test_sample.py"]},
        );
        e.wake_remote(true).unwrap();
        if target == "box" {
            let b = result(&mut e, 0);
            assert_eq!(b.files[0].remote.as_deref(), Some("box"), "{b:?}");
            assert_eq!(b.files[0].states[0].outcome, Outcome::Pass);
            assert!(e.confirm_inputs(1001).unwrap());
            assert!(e.quiet().unwrap());
            let previous = e.ledger().epoch();
            until(|| {
                assert!(pump(&mut e, 30_000).is_none());
                e.ledger().epoch() > previous
            });
            assert!(e.control().quiet);
            assert_eq!(
                e.status().files[0].known.as_ref().unwrap().key.as_ref(),
                Some(&b.files[0].key)
            );
            e.reconcile();
            until(|| {
                assert!(pump(&mut e, 30_001).is_none());
                e.control().ready
            });
            assert!(e.status().files[0].current);
            fs::write(t.0.join("py-hash"), "different").unwrap();
            assert!(!e.confirm_inputs(31_002).unwrap());
            assert!(!e.control().ready);
            assert!(!e.status().files[0].current);
            assert!(e.pending_pass_changed());
            let next = result(&mut e, 30_002);
            assert_ne!(b.files[0].key, next.files[0].key);
            assert_eq!(next.files[0].states[0].outcome, Outcome::Fail);
            assert!(e.quiet().unwrap());
            fs::write(t.0.join("py-hash"), "changed-in-quiet").unwrap();
            let after = result(&mut e, 60_002);
            assert_ne!(next.files[0].key, after.files[0].key);
        } else {
            until(|| {
                pump(&mut e, 0);
                e.control().problem.is_some()
            });
            assert!(e.listing_failure().is_some(), "{:?}", e.status());
        }
        assert!(!t.0.join("local-python").exists());
        e.shutdown().unwrap();
    }
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn pytest_native_fallback() {
    let t = Scratch::new("pyfallback");
    crate::python::python(&t);
    t.write("test_sample.py", "def test_sample(): assert True\n");
    let mut e = setup(&t, lane("down", "local"), single());
    e.wake_remote(true).unwrap();
    let b = result(&mut e, 0);
    assert_eq!(b.files[0].decision, Decision::Accepted, "{b:?}");
    assert_eq!(b.files[0].remote, None);
    assert!(e.confirm_inputs(1001).unwrap());
    let dist = crate::python::site(&t).join("demo-1.dist-info");
    fs::create_dir(&dist).unwrap();
    fs::write(dist.join("METADATA"), "Name: demo\nVersion: 1\n").unwrap();
    assert!(!e.confirm_inputs(1002).unwrap());
    assert!(!e.status().files[0].current);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn routed_pytest_listing_retry_stays_on_the_machine() {
    let t = Scratch::new("pyretry");
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["a.test.mjs"]}],"pytest":[{"name":"py","python":".venv/bin/forbidden","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write("test_sample.py", "def test_case(): assert False\n");
    // A local retry must reach the interpreter, not stop at the install check.
    let venv = t.0.join("repo/.venv");
    let pytest = venv.join("lib/python3.12/site-packages/pytest");
    fs::create_dir_all(&pytest).unwrap();
    fs::write(pytest.join("__init__.py"), "").unwrap();
    fs::create_dir_all(venv.join("bin")).unwrap();
    // The interpreter probe gets an empty environment, including no HOME.
    script(&venv.join("bin/forbidden"), r#": > "$0.started";exit 1"#);
    let local = venv.join("bin/forbidden.started");
    let start = || {
        let e = setup(
            &t,
            lane("box", "not-run"),
            object! {"files"=>array!["a.test.mjs","test_sample.py"],"mixedPython"=>true},
        );
        e.wake_remote(true).unwrap();
        e
    };
    let mut e = start();
    until(|| {
        pump(&mut e, 0);
        let files = e.status().files;
        files.len() == 2 && files.iter().all(|f| f.current)
    });
    let denied = t.0.join("fail-py-list");
    fs::write(&denied, "").unwrap();
    t.write("test_sample.py", "def test_case(): assert True\n");
    e.reconcile();
    let mut now = 1000;
    until(|| {
        pump(&mut e, now);
        !e.failed_runners().is_empty()
    });
    t.write("a.test.mjs", "// edit while pytest is denied\n");
    e.reconcile();
    for restart in [false, true] {
        if restart {
            e.shutdown().unwrap();
            e = start();
            now = 0;
        }
        let attempts = || {
            fs::read_to_string(t.0.join("calls"))
                .unwrap()
                .matches("failed pytest listing")
                .count()
        };
        let before = attempts();
        let mut published = false;
        until(|| {
            now += 25;
            if let Some(b) = pump(&mut e, now) {
                assert_eq!(b.files[0].file.project, "app");
                assert_eq!(b.files[0].remote.as_deref(), Some("box"));
                assert_eq!(b.files[0].decision, Decision::Accepted);
                published = true;
            }
            assert!(!local.exists());
            let files = e.status().files;
            published
                && attempts() >= before + 2
                && files.iter().any(|f| f.file.project == "app" && f.current)
        });
        assert!(e.withheld().covers("py"));
        assert!(
            !e.status()
                .files
                .iter()
                .any(|f| f.file.project == "py" && f.current)
        );
        let failed = e.failed_runners();
        assert_eq!(failed.len(), 1);
        assert!(
            failed[0].reason.contains("pytest listing denied"),
            "{failed:?}"
        );
    }
    // Only the lane's retry can notice this repair. No request or edit.
    fs::remove_file(denied).unwrap();
    until(|| {
        now += 25;
        let Some(b) = pump(&mut e, now) else {
            return false;
        };
        assert_eq!(b.files[0].decision, Decision::Accepted);
        assert_eq!(b.files[0].file.project, "py");
        assert_eq!(b.files[0].remote.as_deref(), Some("box"));
        true
    });
    assert!(e.failed_runners().is_empty());
    assert!(!local.exists());
    e.shutdown().unwrap();
}
