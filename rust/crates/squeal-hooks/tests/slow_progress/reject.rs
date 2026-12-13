use super::*;

fn snapshot() -> SlowProgress {
    let mut slow = begin(400.);
    slow.poll(100, &offline(), &open(&["a"]));
    slow.into_progress().unwrap()
}

fn rejected(p: SlowProgress) -> bool {
    p.restore(Harness::Codex, 0, 400., 600, &offline(), &open(&[]))
        .is_none()
}

#[test]
fn terminal_endpoint_and_restored_machines_cannot_move() {
    let r = open(&["a"]);
    let mut hold = begin(0.);
    assert!(matches!(
        hold.poll(100, &offline(), &r),
        SlowAction::TakeTurn(_)
    ));
    assert!(hold.into_progress().is_none());

    let mut stale = begin(400.);
    stale.poll(100, &offline(), &r);
    let replaced = View {
        handoff_ms: Some(200),
        ..offline()
    };
    assert_eq!(stale.poll(200, &replaced, &r), SlowAction::Silent);
    assert!(stale.into_progress().is_none());

    let mut s = begin(400.);
    let live = View {
        endpoint: true,
        ..offline()
    };
    s.poll(100, &live, &r);
    s.poll(101, &offline(), &r);
    assert!(s.into_progress().is_none());
    let mut moved = resume(begin(400.), 400., 10);
    assert!(moved.clone().into_progress().is_none());
    assert_eq!(moved.poll(9, &offline(), &r), SlowAction::Silent);
    assert_eq!(moved.poll(100, &offline(), &r), SlowAction::Silent);
}

#[test]
fn require_original_harness_wait_start_handoff_and_monotonic_unexpired_clock() {
    let r = open(&["a"]);
    for (h, start, wait, now) in [
        (Harness::ClaudeCode, 0, 400., 100),
        (Harness::Codex, 1, 400., 100),
        (Harness::Codex, 0, 400.0_f64.next_up(), 100),
        (Harness::Codex, 0, 400., 99),
        (Harness::Codex, 0, 400., 3_600_000),
    ] {
        assert!(
            snapshot()
                .restore(h, start, wait, now, &offline(), &r)
                .is_none()
        );
    }
    for v in [
        View {
            idle: false,
            ..offline()
        },
        View {
            handoff_ms: Some(101),
            ..offline()
        },
    ] {
        assert!(
            snapshot()
                .restore(Harness::Codex, 0, 400., 300, &v, &r)
                .is_none()
        );
    }
    for wait in [f64::NAN, f64::INFINITY, -1.] {
        assert!(begin(wait).into_progress().is_none());
        let p = SlowProgress {
            wait_bits: wait.to_bits(),
            phase: SlowPhase::AwaitHandoff,
            ..snapshot()
        };
        assert!(
            p.restore(Harness::Codex, 0, wait, 100, &offline(), &r)
                .is_none()
        );
    }
    let overflowing = Slow::begin(Harness::Codex, u64::MAX - 1000, 0, 400., &r).unwrap();
    assert!(overflowing.into_progress().is_none());
    let mut reversed = begin(400.);
    reversed.poll(150, &offline(), &r);
    reversed.poll(149, &offline(), &r);
    assert!(reversed.into_progress().is_none());
}

#[test]
fn impossible_phases_and_clocks_are_not_pending() {
    for (last_ms, since_ms, down_since_ms) in [
        (200, 99, None),
        (100, 101, None),
        (200, 100, Some(99)),
        (200, 100, Some(201)),
        (500, 100, None),
    ] {
        let phase = SlowPhase::Groups {
            handoff_ms: 100,
            since_ms,
            down_since_ms,
            asked: vec!["a".into()],
        };
        assert!(rejected(SlowProgress {
            last_ms,
            phase,
            ..snapshot()
        }));
    }
    let p = SlowProgress {
        last_ms: 3000,
        phase: SlowPhase::AwaitHandoff,
        ..snapshot()
    };
    assert!(
        p.restore(Harness::Codex, 0, 400., 3000, &offline(), &open(&[]))
            .is_none()
    );
    let mut p = snapshot();
    p.last_ms = 10100;
    p.wait_bits = 20000f64.to_bits();
    assert!(
        p.restore(Harness::Codex, 0, 20000., 10100, &offline(), &open(&[]))
            .is_none()
    );
    for (start, stamp) in [(3000, 999), (3000, 6001), (3000, 3001)] {
        let last_ms = if stamp == 6001 { stamp } else { start };
        let p = SlowProgress {
            started_ms: start,
            last_ms,
            phase: SlowPhase::ReadTree { handoff_ms: stamp },
            ..snapshot()
        };
        let v = View {
            handoff_ms: Some(stamp),
            ..offline()
        };
        assert!(
            p.restore(Harness::Codex, start, 400., last_ms, &v, &open(&[]))
                .is_none()
        );
    }
}

fn with_names(names: Vec<String>) -> SlowProgress {
    let mut p = snapshot();
    let SlowPhase::Groups { asked, .. } = &mut p.phase else {
        panic!()
    };
    *asked = names;
    p
}

#[test]
fn no_duplicate_noncanonical_unowned_or_impossible_names() {
    for names in [
        vec!["a", "a"],
        vec!["b", "a"],
        vec!["c"],
        vec![""],
        vec!["x\0y"],
    ] {
        assert!(rejected(with_names(
            names.into_iter().map(String::from).collect()
        )));
    }
    let p = SlowProgress {
        wait_bits: 0.5f64.to_bits(),
        ..snapshot()
    };
    assert!(
        p.restore(Harness::Codex, 0, 0.5, 100, &offline(), &open(&[]))
            .is_none()
    );
    for name in ["", "x\0y"] {
        let names = [name];
        let malformed = Required {
            tests: &names,
            open_tests: &names,
            ..Required::default()
        };
        let mut slow = begin(400.);
        slow.poll(100, &offline(), &malformed);
        assert!(slow.into_progress().is_none());
    }
    let lint = Required {
        lint: &["a"],
        ..Required::default()
    };
    assert!(
        with_names(vec![])
            .restore(Harness::Codex, 0, 400., 100, &offline(), &lint)
            .is_none()
    );
}

#[test]
fn count_and_retained_bytes_are_independent_limits_on_both_sides() {
    for (mut names, ok) in [
        ((0..1024).map(|i| format!("g{i}")).collect::<Vec<_>>(), true),
        ((0..1025).map(|i| format!("g{i}")).collect(), false),
        (vec!["a".repeat(262143), "b".into()], true),
        (vec!["a".repeat(262144), "b".into()], false),
    ] {
        names.sort();
        let refs: Vec<_> = names.iter().map(String::as_str).collect();
        let r = Required {
            tests: &refs,
            open_tests: &refs,
            ..Required::default()
        };
        let mut slow = begin(400.);
        slow.poll(100, &offline(), &r);
        let exported = slow.into_progress();
        assert_eq!(exported.is_some(), ok);
        if let Some(p) = exported {
            let SlowPhase::Groups { asked, .. } = &p.phase else {
                panic!()
            };
            assert_eq!(asked, &names);
        }
        assert_eq!(
            with_names(names.clone())
                .restore(Harness::Codex, 0, 400., 100, &offline(), &r)
                .is_some(),
            ok
        );
    }
    let mut padded = String::with_capacity(262145);
    padded.push('a');
    assert!(rejected(with_names(vec![padded])));
}
