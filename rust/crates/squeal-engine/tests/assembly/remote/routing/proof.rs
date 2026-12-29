use super::*;

fn proof(loss: &str) {
    for (read, wrote, keep) in [
        ("shots/image.png", "shots", true),
        ("runtime", "other", true),
        ("shots/image.png", "other", false),
        ("data/image.png", "data", false),
    ] {
        let t = Scratch::new(loss);
        t.write(
            "a.test.mjs",
            "import test from 'node:test';test('only',()=>{})",
        );
        t.write(".gitignore", "shots/\n");
        t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"runtimeFiles":[{"project":"app","tests":["a.test.mjs"],"paths":["runtime"]}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
        let mut e = setup(
            &t,
            lane("box", loss),
            object! {"files"=>array!["a.test.mjs"],"read"=>read,"written"=>array![wrote]},
        );
        e.wake_remote(true).unwrap();
        let b = result(&mut e, 0);
        let f = &b.files[0];
        if keep {
            assert_eq!(f.remote.as_deref(), Some("box"), "{read} {b:?}");
            assert_eq!(f.decision, Decision::Accepted, "{read} {b:?}");
        } else {
            assert!(f.remote.is_none(), "{b:?}");
            assert_eq!(f.decision == Decision::Accepted, loss == "local", "{b:?}");
        }
        e.shutdown().unwrap();
    }
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn proof_when_lost_local() {
    proof("local")
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn proof_when_lost_not_run() {
    proof("not-run")
}

/// 032-671: the run read a file that its key did not hold. It is stored when
/// the guest had that file as it is here, and nothing is known of another
/// file that only another worktree's run has read.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_guest_run_that_read_a_new_file_is_saved_when_the_guest_proved_it() {
    let cases = [
        ("proved", true, None, true),
        ("other contents there", false, None, false),
        ("not named", true, Some("other.txt"), false),
        ("edited here", true, Some("facts.txt"), false),
    ];
    for (n, (what, same, meanwhile, saved)) in cases.into_iter().enumerate() {
        let t = Scratch::new(&format!("new{n}"));
        t.write("facts.txt", "1");
        t.write("other.txt", "1");
        let steer = |name: &str, v: Value| {
            fs::write(t.0.join(name), squeal_json::to_string(&v)).unwrap();
        };
        steer(
            "reads",
            object! {"a.test.mjs"=>object!{"paths"=>array!["facts.txt"]}},
        );
        steer("guest", object! {"facts.txt"=>same});
        let hold = t.0.join("hold-run-a.test.mjs");
        fs::write(&hold, "").unwrap();
        let mut e = setup(
            &t,
            lane("box", "not-run"),
            object! {"files"=>array!["a.test.mjs"]},
        );
        e.wake_remote(true).unwrap();
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            e.status().executing
        });
        let sent = e.status().files[0].key.clone();
        match meanwhile {
            Some("other.txt") => {
                let read = object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"app","path"=>"a.test.mjs"},"paths"=>array!["other.txt"],"directories"=>array![]}]};
                assert!(e.merge_shared(Some(&read), &[]).unwrap());
            }
            Some(path) => t.write(path, "2"),
            None => (),
        }
        fs::remove_file(hold).unwrap();
        let first = result(&mut e, 0).files.remove(0);
        assert_eq!(
            first.decision == Decision::Accepted,
            saved,
            "{what}: {first:?}"
        );
        if saved {
            assert_eq!(first.remote.as_deref(), Some("box"));
            assert_ne!(first.key, sent, "{what}");
            assert!(e.status().files[0].current);
        }
        e.shutdown().unwrap();
    }
}

/// 032-674: an edit of the file that this run was the first to read. The next
/// run starts at once and not after two quiet minutes.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_guest_run_that_an_edit_overtook_starts_again_at_once() {
    // The engine learns of the edit during the run, or only after.
    for (vitest, late) in [(false, false), (false, true), (true, false), (true, true)] {
        let what = format!("vitest {vitest}, late {late}");
        let t = Scratch::new(&format!("overtaken{vitest}{late}"));
        if vitest {
            t.write(
                "squeal.config.json",
                r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}"#,
            );
        }
        t.write("facts.txt", "1");
        let reads = object! {"a.test.mjs"=>object!{"paths"=>array!["facts.txt"]}};
        fs::write(t.0.join("reads"), squeal_json::to_string(&reads)).unwrap();
        fs::write(t.0.join("guest"), r#"{"facts.txt":true}"#).unwrap();
        let hold = t.0.join("hold-run-a.test.mjs");
        fs::write(&hold, "").unwrap();
        let mut e = setup(
            &t,
            lane("box", "not-run"),
            // The guest's runner knows of no test that a change reaches.
            object! {"files"=>array!["a.test.mjs"],"graph"=>object!{}},
        );
        // The first run is the work of an edit, not of the start.
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            e.status().ready
        });
        t.write("a.test.mjs", "// edited");
        e.reconcile();
        e.wake_remote(true).unwrap();
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            e.status().executing
        });
        t.write("facts.txt", "2");
        e.reconcile();
        if !late {
            for _ in 0..60 {
                assert!(pump(&mut e, 0).is_none());
                std::thread::sleep(Duration::from_millis(4));
            }
        }
        fs::remove_file(hold).unwrap();
        // The engine's clock stands still.
        let first = result(&mut e, 0).files.remove(0);
        assert_ne!(first.decision, Decision::Accepted, "{what}: {first:?}");
        let next = result(&mut e, 0).files.remove(0);
        assert_eq!(next.decision, Decision::Accepted, "{what}: {next:?}");
        assert_eq!(next.remote.as_deref(), Some("box"));
        e.shutdown().unwrap();
    }
}

// 032-1160: a browser group creates a runtime file on the guest. The
// worktree has none, including when a later pass reads the same file.
fn browser(read: &str, rewritten: bool) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new("browser");
    t.write(
        "squeal.config.json",
        r#"{
        "checks":[{"name":"browser","runner":"vitest","at":"edit","maxParallel":1,"maxWorkers":1}],
        "runtimeFiles":[{"project":"","tests":["a.test.mjs"],"paths":["made"],"createdByRun":true}],
        "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}
    }"#,
    );
    if rewritten {
        fs::write(
            t.0.join("reads"),
            r#"{"a.test.mjs":{"rewritten":["made"]}}"#,
        )
        .unwrap();
    }
    let peer = object! {"files"=>array!["a.test.mjs"],"made"=>true,"read"=>read};
    let mut e = setup(&t, lane("box", "not-run"), peer);
    e.wake_remote(true).unwrap();
    (t, e)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_runtime_file_read_on_the_guest_is_proved_there() {
    for (path, rewritten) in [("made", false), ("", true)] {
        let (_t, mut e) = browser(path, rewritten);
        let b = result(&mut e, 0);
        assert_eq!(b.files[0].decision, Decision::Accepted, "{path} {b:?}");
        assert_eq!(b.files[0].remote.as_deref(), Some("box"));
        assert!(e.status().files[0].current);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_unrelated_guest_only_read_keeps_its_refusal_instead_of_running_again() {
    let (_t, mut e) = browser("unrelated", false);
    let b = result(&mut e, 0);
    assert_eq!(b.files[0].decision, Decision::Unknown, "{b:?}");
    assert_eq!(e.status().files[0].phase, Some(Phase::Unknown));
    assert!(!e.status().files[0].current);
    let reason = b.files[0].states[0].summary.as_ref().unwrap().to_string();
    assert!(
        reason.contains("unrelated exists only on the remote"),
        "{reason}"
    );
    e.shutdown().unwrap();
}
