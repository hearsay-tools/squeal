//! 032-752: a failed wake has not answered the edit or request.
use super::*;

#[derive(Clone, Copy)]
enum Demand {
    Edit,
    Named,
    All,
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_survives_a_failed_wake() {
    retry(Demand::Edit);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_named_wait_survives_a_failed_wake() {
    retry(Demand::Named);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_backlog_request_survives_a_failed_wake() {
    retry(Demand::All);
}

fn retry(demand: Demand) {
    for runners in ["node", "pytest", "both"] {
        let t = Scratch::new("retry-wake");
        let node = object! {"name"=>"app","include"=>array!["a.test.mjs"]};
        let py = object! {"name"=>"py","include"=>array!["test_sample.py"]};
        let baseline = object! {"onStart"=>"lookup-only"};
        let settings = match runners {
            "node" => object! {"nodeTest"=>array![node],"baseline"=>baseline},
            "pytest" => object! {"pytest"=>array![py],"baseline"=>baseline},
            _ => object! {"nodeTest"=>array![node],"pytest"=>array![py],"baseline"=>baseline},
        };
        t.write("test_sample.py", "def test_case(): assert False\n");
        t.write("squeal.config.json", &to_string(&settings));
        let clock = Arc::new(AtomicI64::new(0));
        let mut e = machine(&t, clock.clone());
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            e.control().ready
        });
        clock.store(601, SeqCst);
        until_in(4, || operations(&t).contains("sleep"));
        let denial = t.0.join("fail-wake");
        fs::write(&denial, "").unwrap();
        if matches!(demand, Demand::Edit) {
            if runners == "node" {
                t.write("a.test.mjs", "export default 2;");
            } else {
                t.write("test_sample.py", "def test_case(): assert True\n");
            }
        } else {
            // Questions ask for a fresh listing before selecting files.
            e.retry_failed();
        }
        e.reconcile();
        until(|| {
            assert!(pump(&mut e, 1000).is_none());
            operations(&t).contains("wake") && e.control().problem.is_some()
        });
        // A scan that lists the other runner despite the first refusal
        // may see the same outage on both lanes, once each.
        let denied = operations(&t);
        assert!(
            denied == "acquire\nsleep\nwake\n"
                || runners == "both" && denied == "acquire\nsleep\nwake\nwake\n",
            "{denied:?}"
        );
        fs::remove_file(denial).unwrap();
        clock.store(31_000, SeqCst);
        // No new user input. Allow both discovery and lane backoff to expire.
        let mut ran = vec![];
        let mut asked = matches!(demand, Demand::Edit);
        until(|| {
            if let Some(b) = pump(&mut e, 32_000) {
                for file in b.files {
                    assert_eq!(file.remote.as_deref(), Some("cmd:one"));
                    ran.push(file.file.path);
                }
            }
            if !asked && e.control().ready {
                let files: Vec<_> = e.status().files.into_iter().map(|f| f.file).collect();
                match demand {
                    Demand::Named => e.request(&files[..1], 60_000).unwrap(),
                    Demand::All => e.request_backlog(&files).unwrap(),
                    Demand::Edit => unreachable!(),
                }
                asked = true;
            }
            !ran.is_empty() && e.control().ready && e.unfinished().next().is_none()
        });
        assert_eq!(operations(&t), format!("{denied}wake\n"));
        let both = runners == "both" && matches!(demand, Demand::All);
        assert_eq!(ran.len(), if both { 2 } else { 1 });
        assert!(!e.remote().unwrap().wake_failed());
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_request_for_one_missing_part_survives_a_failed_wake() {
    let t = Scratch::new("gap-wake");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = idle(&t, clock.clone());
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    let denial = t.0.join("fail-wake");
    fs::write(&denial, "").unwrap();
    e.retry_failed();
    until(|| {
        assert!(pump(&mut e, 1000).is_none());
        operations(&t).contains("wake") && e.step(1000, 2000).unwrap() > 1010
    });
    fs::remove_file(denial).unwrap();
    clock.store(31_000, SeqCst);
    let b = result(&mut e, 32_000);
    assert_eq!(b.files[0].file.project, "py");
    assert_eq!(b.files[0].remote.as_deref(), Some("cmd:one"));
    assert_eq!(operations(&t), "acquire\nsleep\nwake\nwake\n");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn sleep_after_the_listing_answer_is_not_a_failed_wake() {
    let t = Scratch::new("answered-wake");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = idle(&t, clock.clone());
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    e.retry_failed();
    let hold = hold_retry(&t, &mut e, "testFiles");
    fs::remove_file(hold).unwrap();
    // The guest already answered. Let the machine sleep before polling
    // the failed listing on the owner loop.
    until(|| {
        matches!(
            e.remote().unwrap().sleep_remote().unwrap(),
            squeal_remote::machine_share::SleepOutcome::Slept { .. }
        )
    });
    until(|| e.step(2000, 3000).unwrap() > 2010);
    until(|| e.step(9000, 10_000).unwrap() > 9010 || operations(&t).matches("wake").count() > 1);
    assert_eq!(operations(&t), "acquire\nsleep\nwake\nsleep\n");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_survives_another_tree_holding_the_only_slot() {
    use squeal_remote::{
        lease::{
            LeaseClock, Liveness,
            slot::{SlotClaim, SlotClaimant, SlotKey},
        },
        prune::registry_path,
        registry::Registry,
    };
    let t = Scratch::new("no-slot");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = with_pool(&t, clock.clone(), single(), |pool| {
        pool.insert("maxLeases", 1);
    });
    result(&mut e, 0);
    assert_eq!(slots(&t), 1);
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep") && slots(&t) == 0);
    let path = registry_path(&t.reg().env);
    let db = Registry::new(&path);
    let lease = LeaseClock {
        here: "another-scope",
        now: 601,
        daemon_live: &|_| Liveness::Unknown,
    };
    let other = SlotClaimant::new("guests", "other", "other", &t.0);
    let SlotClaim::Held(slot) = db.claim_slot(other, lease, || Some(1)).unwrap() else {
        panic!()
    };
    t.write("a.test.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 1000).is_none());
        e.control().problem.is_some()
    });
    assert!(e.control().problem.unwrap().contains("pool guests is full"));
    assert_eq!(operations(&t), "acquire\nsleep\n");
    assert!(
        db.release_slot(SlotKey(slot.id.as_str().unwrap()), lease.owner("other"))
            .unwrap()
    );
    clock.store(31_000, SeqCst);
    until(|| pump(&mut e, 32_000).is_some_and(|b| b.files[0].remote.as_deref() == Some("cmd:one")));
    assert_eq!(operations(&t), "acquire\nsleep\nwake\n");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_partial_listing_does_not_wake_a_second_time_until_asked() {
    let t = Scratch::new("partial-wake");
    let clock = Arc::new(AtomicI64::new(0));
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["a.test.mjs"]}],"pytest":[{"name":"py","include":["test_sample.py"]}],"baseline":{"onStart":"lookup-only"}}"#);
    t.write("test_sample.py", "def test_case(): assert False\n");
    let mut e = machine(&t, clock.clone());
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.control().ready
    });
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    // Node's wake fails. Pytest reaches the guest and publishes alone.
    fs::write(t.0.join("fail-once"), "").unwrap();
    e.retry_failed();
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 1000).is_none());
        e.control().ready && !e.failed_runners().is_empty()
    });
    assert_eq!(e.failed_runners()[0].runner, "node-test");
    clock.store(1202, SeqCst);
    until_in(4, || operations(&t).matches("sleep").count() == 2);
    // The timer must leave the published sibling available while asleep.
    clock.store(31_000, SeqCst);
    until(|| {
        assert!(pump(&mut e, 32_000).is_none());
        assert_eq!(operations(&t), "acquire\nsleep\nwake\nwake\nsleep\n");
        e.control().ready && e.step(32_000, 33_000).unwrap() > 32_010
    });
    // Each step after it finds the timer due again.
    for now in [34_000, 36_000] {
        until(|| {
            assert!(pump(&mut e, now).is_none());
            e.step(now, 1000 + now as i64).unwrap() > now + 10
        });
        assert!(e.control().ready, "at {now}");
    }
    assert_eq!(operations(&t), "acquire\nsleep\nwake\nwake\nsleep\n");
    assert_eq!(e.failed_runners().len(), 1);
    e.retry_failed();
    until(|| {
        assert!(pump(&mut e, 36_000).is_none());
        e.control().ready && e.failed_runners().is_empty()
    });
    assert_eq!(operations(&t), "acquire\nsleep\nwake\nwake\nsleep\nwake\n");
    e.shutdown().unwrap();
}
