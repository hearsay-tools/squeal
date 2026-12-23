//! Direct, remote and returning routes at a permanent cap of one, and the
//! contrasts that must not narrow: temporary pressure, the first cold
//! fallback and a root whose limits are not registered yet.
use super::*;

fn engine(t: &Scratch, o: &Owner, planning: &str, loss: &str, peer: Value) -> WorktreeEngine {
    fs::write(t.0.join("local-peer"), "").unwrap();
    let e = with_capacity(t, entry(planning, loss), peer, Some(&o.seat));
    e.wake_remote(true).unwrap();
    e
}
fn all_files() -> String {
    FILES.join(",")
}
/// After the exact ack nothing stays charged, here or on the host.
fn settled(t: &Scratch, o: &mut Owner, e: &mut WorktreeEngine) {
    o.until(t, e, |o| o.usage() == local(0) && o.agent.held() == 0);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn direct_runs_whole_at_the_permanent_cap() {
    for cap in [Cap::Host, Cap::Project] {
        let t = Scratch::new("hosted-direct");
        let mut o = Owner::new(cap, true);
        let peer = peer(&t, Value::Null);
        vitest(&t, r#","remote":{"alwaysLocal":["**/*.test.mjs"]}"#);
        let mut e = engine(&t, &o, "local", "not-run", peer);
        let batches = o.all(&t, &mut e);
        uncancelled(&t, &batches);
        assert!(batches[0].files.iter().all(|f| f.remote.is_none()));
        assert!(admits(&t).is_empty(), "{cap:?}: {}", calls(&t));
        assert!(
            o.asks.iter().all(|a| (a.want, a.least) == (2, 2)),
            "{:?}",
            o.asks
        );
        assert_eq!(
            o.agent.demands,
            [(Purpose::Planner, 2, 1, host::Kind::Backlog)],
            "{cap:?}: raw want, agreed least"
        );
        assert_eq!(o.agent.answers, [1], "{cap:?}");
        let ran = format!("here fast workers=1 {}", all_files());
        assert_eq!(runs(&t), [ran], "{cap:?}: {}", calls(&t));
        assert_eq!(o.at_result, Some((local(1), 1)), "{cap:?}");
        settled(&t, &mut o, &mut e);
        assert_eq!(o.agent.released, [1], "{cap:?}");
        e.shutdown().unwrap();
    }
}

/// D16: remote work costs no local permit. The destination keeps its own
/// permanent cap of one (367 s4) under the raw 2/2 ask.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn remote_asks_two_of_two_and_runs_whole_at_the_destinations_grant() {
    let t = Scratch::new("hosted-remote");
    let mut o = Owner::new(Cap::Host, true);
    let peer = peer(&t, object! {"most"=>1});
    let mut e = engine(&t, &o, "local", "not-run", peer);
    let batches = o.all(&t, &mut e);
    uncancelled(&t, &batches);
    let remote = |f: &squeal_engine::outcomes::FileOutcome| f.remote.as_deref() == Some("box");
    assert!(batches[0].files.iter().all(remote), "{batches:?}");
    assert_eq!(admits(&t), ["background want=2 least=2"], "{}", calls(&t));
    let ran = format!("there fast workers=1 {}", all_files());
    assert_eq!(runs(&t), [ran], "{}", calls(&t));
    assert!(
        o.asks.is_empty() && o.agent.demands.is_empty(),
        "{:?}",
        o.asks
    );
    assert_eq!(o.at_result, Some((local(0), 0)));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_leased_return_runs_whole_at_the_permanent_cap() {
    for cap in [Cap::Host, Cap::Project] {
        let t = Scratch::new("hosted-return");
        fs::write(t.0.join("lose-admit"), "").unwrap();
        let mut o = Owner::new(cap, true);
        let peer = peer(&t, Value::Null);
        let mut e = engine(&t, &o, "local", "local", peer);
        o.returned(&t, &mut e);
        let batches = o.all(&t, &mut e);
        uncancelled(&t, &batches);
        assert!(batches[0].files.iter().all(|f| f.remote.is_none()));
        assert_eq!(admits(&t), ["background want=2 least=2"], "{}", calls(&t));
        assert!(
            o.asks.iter().all(|a| (a.want, a.least) == (2, 2)),
            "{:?}",
            o.asks
        );
        let planned = [(Purpose::Planner, 2, 1, host::Kind::Backlog)];
        assert_eq!(o.agent.demands, planned, "as a direct run");
        assert_eq!(o.agent.answers, [1], "{cap:?}");
        let ran = format!("here fast workers=1 {}", all_files());
        assert_eq!(runs(&t), [ran], "{cap:?}: {}", calls(&t));
        assert_eq!(o.at_result, Some((local(1), 1)), "charged until the ack");
        settled(&t, &mut o, &mut e);
        assert_eq!(o.agent.released, [1]);
        e.shutdown().unwrap();
    }
}

/// One free permit of two is pressure, not a cap: the floor waits, then
/// runs at 2. Both a direct run and one that came back.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn one_free_of_two_waits_for_the_floor() {
    for (planning, loss, direct) in [("local", "not-run", true), ("local", "local", false)] {
        let t = Scratch::new("hosted-pressure");
        let mut o = Owner::new(Cap::Two, true);
        o.agent.foreign(1);
        let peer = peer(&t, Value::Null);
        if direct {
            vitest(&t, r#","remote":{"alwaysLocal":["**/*.test.mjs"]}"#);
        } else {
            fs::write(t.0.join("lose-admit"), "").unwrap();
        }
        let mut e = engine(&t, &o, planning, loss, peer);
        if !direct {
            o.returned(&t, &mut e);
        }
        o.until(&t, &mut e, |o| !o.agent.answers.is_empty());
        o.idle(&t, &mut e, 500);
        assert!(runs(&t).is_empty(), "{}", calls(&t));
        assert!(
            o.agent.answers.iter().all(|a| *a == 0),
            "{:?}",
            o.agent.answers
        );
        assert!(
            o.agent.demands.iter().all(|d| (d.1, d.2) == (2, 2)),
            "{:?}",
            o.agent.demands
        );
        o.agent.clear_foreign();
        let batches = o.all(&t, &mut e);
        uncancelled(&t, &batches);
        assert_eq!(o.agent.answers.last(), Some(&2), "{:?}", o.agent.answers);
        let ran = format!("here fast workers=2 {}", all_files());
        assert_eq!(runs(&t), [ran], "direct {direct}: {}", calls(&t));
        assert_eq!(o.at_result, Some((local(2), 2)));
        settled(&t, &mut o, &mut e);
        e.shutdown().unwrap();
    }
}

/// 367 F3 and W6, stable parity: the first cold fallback is planned here
/// before the local table exists, so it asks the defaults.
/// Lazy: the local launch starts only for that fallback.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_first_cold_fallback_asks_the_defaults_at_the_cap() {
    let t = Scratch::new("hosted-cold");
    fs::write(t.0.join("lose-admit"), "").unwrap();
    let mut o = Owner::new(Cap::Host, true);
    let peer = peer(&t, Value::Null);
    let mut e = engine(&t, &o, "remote", "local", peer);
    o.returned(&t, &mut e);
    let batches = o.all(&t, &mut e);
    uncancelled(&t, &batches);
    let calls = calls(&t);
    assert_eq!(admits(&t), ["background want=4 least=1"], "{calls}");
    let here = calls.find(" here start").expect(&calls);
    assert!(calls.find(" admit ").unwrap() < here, "lazy: {calls}");
    assert_eq!(
        o.agent.demands,
        [(Purpose::Planner, 4, 1, host::Kind::Backlog)]
    );
    let ran = format!("here fast workers=1 {}", all_files());
    assert_eq!(runs(&t), [ran], "{calls}");
    settled(&t, &mut o, &mut e);
    e.shutdown().unwrap();
}

/// Before the daemon registers the root's limits the clone limit stands
/// in: nothing is agreed, so a host grant of one is below the minimum and
/// the floor waits. Registration then lets the same tier run at the cap.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn before_limits_the_floor_waits_then_runs_at_the_cap() {
    let t = Scratch::new("hosted-pre-limits");
    let mut o = Owner::new(Cap::Host, false);
    let peer = peer(&t, Value::Null);
    vitest(&t, r#","remote":{"alwaysLocal":["**/*.test.mjs"]}"#);
    let mut e = engine(&t, &o, "local", "not-run", peer);
    o.until(&t, &mut e, |o| !o.agent.demands.is_empty());
    o.idle(&t, &mut e, 500);
    assert!(runs(&t).is_empty(), "{}", calls(&t));
    assert_eq!(o.agent.held(), 0, "a stale stage is closed at once");
    let before = o.agent.demands.clone();
    assert!(before.iter().all(|d| (d.1, d.2) == (2, 2)), "{before:?}");
    o.agent.limits(o.seat.root());
    let batches = o.all(&t, &mut e);
    uncancelled(&t, &batches);
    assert_eq!(o.agent.demands.last().map(|d| (d.1, d.2)), Some((2, 1)));
    let ran = format!("here fast workers=1 {}", all_files());
    assert_eq!(runs(&t), [ran], "{}", calls(&t));
    settled(&t, &mut o, &mut e);
    e.shutdown().unwrap();
}

/// W2 without a split: two files fail on the destination as outside Git
/// and only they return, once, at the cap. The two proven there are not
/// run again.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_partial_remote_completion_returns_only_the_rest() {
    let t = Scratch::new("hosted-partial");
    let mut o = Owner::new(Cap::Host, true);
    let peer = peer(&t, object! {"notRepo"=>array!["c.test.mjs","d.test.mjs"]});
    let mut e = engine(&t, &o, "local", "local", peer);
    let there = o.next(&t, &mut e);
    let here = o.next(&t, &mut e);
    let row = |b: &ResultBatch, i: usize| {
        let f = &b.files[i];
        (f.file.path.clone(), f.decision, f.remote.clone())
    };
    let kept = |p: &str| (p.into(), Decision::Accepted, Some("box".to_owned()));
    let queued = |p: &str| (p.into(), Decision::Cancelled, None);
    assert_eq!(row(&there, 0), kept("a.test.mjs"), "{there:?}");
    assert_eq!(row(&there, 1), kept("b.test.mjs"), "{there:?}");
    assert_eq!(row(&there, 2), queued("c.test.mjs"), "{there:?}");
    assert_eq!(row(&there, 3), queued("d.test.mjs"), "{there:?}");
    let ran = |p: &str| (p.into(), Decision::Accepted, None);
    assert_eq!(row(&here, 0), ran("c.test.mjs"), "{here:?}");
    assert_eq!(row(&here, 1), ran("d.test.mjs"), "{here:?}");
    assert_eq!((here.files.len(), here.end), (2, End::Completed));
    assert_eq!(admits(&t), ["background want=2 least=2"], "{}", calls(&t));
    let ran = [
        format!("there fast workers=2 {}", all_files()),
        "here fast workers=1 c.test.mjs,d.test.mjs".to_owned(),
    ];
    assert_eq!(runs(&t), ran, "{}", calls(&t));
    assert_eq!(o.agent.answers, [1], "{:?}", o.agent.demands);
    assert_eq!(o.at_result, Some((local(1), 1)));
    settled(&t, &mut o, &mut e);
    e.shutdown().unwrap();
}

/// Cancel while the return's run waits for the host, then while its leased run
/// is held. The cancelled tier ends its charge by the exact ack; its files
/// go back to the queue and run once more, through a fresh host demand. Files
/// that only wait have no tier to cancel, and their demand stands.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn cancelling_a_return_releases_it_before_the_files_run_again() {
    for running in [false, true] {
        let t = Scratch::new("hosted-cancel");
        fs::write(t.0.join("lose-admit"), "").unwrap();
        let mut o = Owner::new(Cap::Host, true);
        if !running {
            o.agent.foreign(1);
        }
        let peer = peer(&t, object! {"holdHere"=>running});
        let mut e = engine(&t, &o, "local", "local", peer);
        o.returned(&t, &mut e);
        if running {
            o.until(&t, &mut e, |_| calls(&t).contains(" held"));
            assert_eq!((o.usage(), o.agent.held()), (local(1), 1));
        } else {
            o.until(&t, &mut e, |o| o.agent.answers.contains(&0));
        }
        e.cancel().unwrap();
        if running {
            let b = o.next(&t, &mut e);
            assert_eq!(b.end, End::Cancelled, "{b:?}\n{}", calls(&t));
            assert_eq!(b.files.len(), 4, "{b:?}");
        } else {
            // Only queued files wait, so there is no run to cut.
            o.idle(&t, &mut e, 100);
            assert!(runs(&t).is_empty(), "{}", calls(&t));
        }
        let first = o.agent.demands.len();
        if running {
            assert_eq!(o.agent.released, [1], "released at the ack");
        } else {
            assert!(o.agent.leases.is_empty());
            o.agent.clear_foreign();
        }
        let again = o.all(&t, &mut e);
        whole(&t, &again);
        let fresh = o.agent.demands.len() > first;
        assert_eq!(fresh, running, "{:?}", o.agent.demands);
        let ran = format!("here fast workers=1 {}", all_files());
        let expected = if running {
            vec![ran.clone(), ran]
        } else {
            vec![ran]
        };
        assert_eq!(runs(&t), expected, "{}", calls(&t));
        settled(&t, &mut o, &mut e);
        e.shutdown().unwrap();
    }
}
