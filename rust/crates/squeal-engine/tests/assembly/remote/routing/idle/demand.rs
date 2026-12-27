//! 032-961: a fresh request need not wait for an earlier failed wake.
use super::*;

fn denied(t: &Scratch, clock: Arc<AtomicI64>) -> WorktreeEngine {
    let mut e = machine_with(t, clock.clone(), single());
    result(&mut e, 0);
    clock.store(601, SeqCst);
    until_in(4, || operations(t).contains("sleep"));
    fs::write(t.0.join("fail-wake"), "").unwrap();
    t.write("a.test.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 1000).is_none());
        e.control().problem.is_some()
    });
    assert_eq!(operations(t), "acquire\nsleep\nwake\n");
    e
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn fresh_demand_reaches_the_machine_before_lane_backoff() {
    for edit in [false, true] {
        let t = Scratch::new("early-wake");
        let clock = Arc::new(AtomicI64::new(0));
        let mut e = denied(&t, clock.clone());
        fs::remove_file(t.0.join("fail-wake")).unwrap();
        clock.store(1100, SeqCst);
        if edit {
            t.write("a.test.mjs", "export default 3;");
        } else {
            e.retry_failed();
        }
        e.reconcile();
        // A Mac can tell of the edit after the full look. The engine then waits
        // a moment for more, so time has to pass until it wakes the machine.
        let mut body = None;
        until(|| {
            let woken = operations(&t).matches("wake").count() == 2;
            let now = clock.fetch_add(i64::from(!woken), SeqCst) as u64;
            body = pump(&mut e, now);
            body.is_some()
        });
        assert_eq!(operations(&t), "acquire\nsleep\nwake\nwake\n");
        assert_eq!(body.unwrap().files[0].remote.as_deref(), Some("cmd:one"));
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn fresh_demand_is_bounded_and_does_not_move_the_automatic_retry() {
    let t = Scratch::new("many-wakes");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = denied(&t, clock.clone());
    // A burst of requests can only buy one more reach per five seconds.
    // The edit at 3001 owes a wake exactly at 7000, without more input.
    for (now, ask, count) in [
        (2000, true, 2),
        (3001, true, 2),
        (4001, false, 2),
        (5001, false, 2),
        (6001, false, 2),
        (7000, false, 3),
        (24_000, false, 3),
        (31_000, false, 4),
    ] {
        clock.store(now, SeqCst);
        if now == 3001 {
            t.write("a.test.mjs", "export default 3;");
            e.reconcile();
        } else if ask {
            e.retry_failed();
            e.reconcile();
        }
        let now = now as u64;
        until(|| {
            let next = e.step(now, now as i64 + 1000).unwrap();
            if let Some((token, write)) = e.pending() {
                assert!(matches!(write, Write::Revision(_)));
                e.ack(token).unwrap();
            }
            next > now + 10 && e.control().problem.is_some()
        });
        assert_eq!(operations(&t).matches("wake").count(), count, "at {now}");
        if now == 6001 {
            assert_eq!(e.remote().unwrap().wake_retry_in(), Some(999));
            // The watcher may be due sooner, never sleep past the chance.
            clock.store(6999, SeqCst);
            assert!(e.step(6999, 7999).unwrap() <= 7000);
            assert_eq!(operations(&t).matches("wake").count(), 2);
        }
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn demand_during_a_hanging_wake_waits_for_the_answer() {
    let t = Scratch::new("hanging-wake");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = machine_with(&t, clock.clone(), single());
    result(&mut e, 0);
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    let hold = t.0.join("hold-wake");
    fs::write(&hold, "").unwrap();
    t.write("a.test.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 1000).is_none());
        operations(&t).contains("wake")
    });
    e.retry_failed();
    clock.store(8000, SeqCst);
    assert!(pump(&mut e, 8000).is_none());
    let during = operations(&t);
    fs::remove_file(hold).unwrap();
    assert_eq!(during, "acquire\nsleep\nwake\n");
    // The engine asks again a moment after the refusal, so time has to pass.
    clock.store(9000, SeqCst);
    until(|| {
        let now = clock.fetch_add(1, SeqCst) as u64;
        pump(&mut e, now).is_some_and(|b| b.files[0].remote.as_deref() == Some("cmd:one"))
    });
    assert_eq!(operations(&t), "acquire\nsleep\nwake\nwake\n");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn recreated_gap_lanes_share_the_same_early_budget() {
    let t = Scratch::new("gap-budget");
    let clock = Arc::new(AtomicI64::new(0));
    let mut e = idle(&t, clock.clone());
    clock.store(601, SeqCst);
    until_in(4, || operations(&t).contains("sleep"));
    fs::remove_file(t.0.join("fail-py-list")).unwrap();
    fs::write(t.0.join("fail-wake"), "").unwrap();
    for (now, count) in [(1000, 1), (2000, 2), (3000, 2), (6001, 2)] {
        clock.store(now, SeqCst);
        if now <= 3000 {
            e.retry_failed();
        }
        let now = now as u64;
        until(|| {
            assert!(pump(&mut e, now).is_none());
            e.step(now, 1000 + now as i64).unwrap() > now + 10
        });
        assert_eq!(operations(&t).matches("wake").count(), count, "at {now}");
    }
    fs::remove_file(t.0.join("fail-wake")).unwrap();
    clock.store(7000, SeqCst);
    let b = result(&mut e, 7000);
    assert_eq!(b.files[0].file.project, "py");
    assert_eq!(b.files[0].remote.as_deref(), Some("cmd:one"));
    assert_eq!(operations(&t).matches("wake").count(), 3);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn another_tree_neither_spends_nor_receives_the_chance() {
    let one = Scratch::new("first-tree");
    let two = Scratch::new("second-tree");
    let clock = Arc::new(AtomicI64::new(0));
    let mut a = denied(&one, clock.clone());
    let other = Arc::new(AtomicI64::new(0));
    let mut b = denied(&two, other.clone());
    other.store(2000, SeqCst);
    clock.store(2000, SeqCst);
    for t in [&one, &two] {
        fs::remove_file(t.0.join("fail-wake")).unwrap();
    }
    a.retry_failed();
    until(|| {
        assert!(pump(&mut b, 2000).is_none());
        pump(&mut a, 2000).is_some()
    });
    assert_eq!(operations(&two).matches("wake").count(), 1);
    b.retry_failed();
    until(|| pump(&mut b, 2000).is_some());
    for t in [&one, &two] {
        assert_eq!(operations(t).matches("wake").count(), 2);
    }
    a.shutdown().unwrap();
    b.shutdown().unwrap();
}
