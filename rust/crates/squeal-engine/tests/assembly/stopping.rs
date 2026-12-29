//! 032-789. A stop saves what the runs had finished, and starts nothing.
use super::discovery::busy::now;
use super::lanes::*;
use super::*;

/// As the daemon's turn between two steps. It claims a run's keys, then sends
/// it, but not in a stop.
fn saved(w: &mut Watched) {
    if let Some((token, write)) = w.e.pending() {
        if let Write::Results(r) = write {
            w.batches.push(r.clone());
        }
        w.e.ack(token).unwrap();
    }
    std::thread::sleep(Duration::from_millis(3));
}
fn serve(w: &mut Watched) {
    saved(w);
    if let Some((run, _)) = w.e.pending_claim() {
        w.e.send_prepared(run, true).unwrap();
    }
}
fn step(w: &mut Watched) {
    let at = now();
    w.e.step(at, 1_000 + at as i64).unwrap();
}

/// An edit's run needs no place in the pool. It waited for its claim, which
/// nobody makes in a stop, and the stop waited for it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_starts_no_run_while_a_stop_saves_the_last_results() {
    let t = Scratch::new("stopping");
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"node","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    // Two of them run at once.
    for name in ["a", "b", "c"] {
        file(&t, &format!("{name}.test.mjs"));
    }
    hold(&t, &["b", "c"]);
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.e.require_claims();
    until(|| {
        step(&mut w);
        serve(&mut w);
        w.said("a.test.mjs") == [PASS] && ran(&t).len() == 3 && w.e.control().ready
    });

    // The keys of an edit wait for their write as `b` ends beside `c`.
    t.write("a.mjs", "export default 2;");
    until(|| {
        step(&mut w);
        if matches!(w.e.pending(), Some((_, Write::Inventory(_)))) {
            return true;
        }
        serve(&mut w);
        false
    });
    release(&t, "b");
    let end = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < end {
        step(&mut w);
        std::thread::sleep(Duration::from_millis(3));
    }
    assert!(w.e.has_unsaved_runs());

    w.e.stop_runs().unwrap();
    until(|| {
        let at = now();
        w.e.step_with(at, 1_000 + at as i64, |_| None, |_| {})
            .unwrap();
        assert!(w.e.pending_claim().is_none(), "{:?}", w.e.status());
        saved(&mut w);
        !w.e.has_unsaved_runs()
    });
    assert_eq!(w.said("b.test.mjs"), [PASS]);
    assert_eq!(ran(&t).len(), 3);
    w.once();
    w.e.shutdown().unwrap();
}

/// The confirmation of an earlier failure cannot speak for a new warm-up,
/// even when it has the same file and key and has not left the scheduler.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn warmup_cannot_claim_a_second_look() {
    let t = Scratch::new("warmup-second");
    t.write("n.mjs", "export default 2;");
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.settled();
    assert_eq!(w.said("a.test.mjs"), [FAIL]);
    w.e.require_claims();
    let first = &w.batches[0].files[0];
    w.e.owe_second_looks(vec![(first.file.clone(), first.key.clone())]);
    until(|| {
        step(&mut w);
        saved(&mut w);
        w.e.pending_claim().is_some()
    });
    assert!(!w.e.runs_first_looks());
    w.e.observe_warmup("new", |_| true);
    assert!(!w.e.pending_warmup("new"));
    serve(&mut w);
    w.until("second result", |w| w.batches.len() == 2);
    assert_eq!(w.said("a.test.mjs"), [FAIL, FAIL]);
    w.e.shutdown().unwrap();
}
