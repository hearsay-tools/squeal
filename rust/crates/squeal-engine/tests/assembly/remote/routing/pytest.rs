use super::*;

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
