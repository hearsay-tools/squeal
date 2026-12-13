use super::*;

fn idle(stamp: u64) -> View<'static> {
    View {
        idle: true,
        handoff_ms: Some(stamp),
        endpoint: true,
        ..Default::default()
    }
}

fn open() -> Required<'static> {
    Required {
        tests: &["e2e", "slow"],
        lint: &["lint"],
        group_texts: true,
        open_tests: &["slow", "slow", "e2e"],
        open_lint: &["lint", "lint"],
        ..Default::default()
    }
}

#[test]
fn freshness_from_process_start_not_dispatch_and_one_idle_handoff_only() {
    for (stamp, accept) in [(7999, false), (8000, true), (13000, true), (13001, false)] {
        let mut slow = Slow::begin(Harness::Codex, 10000, 0, 500.0, &open()).unwrap();
        let mut v = idle(stamp);
        assert_eq!(
            matches!(slow.poll(14000, &v, &open()), SlowAction::Request { .. }),
            accept
        );
        v.handoff_ms = Some(stamp + 1);
        assert_eq!(slow.poll(14500, &v, &open()), SlowAction::Silent);
    }
    let mut slow = Slow::begin(Harness::ClaudeCode, 10000, 0, 0.0, &open()).unwrap();
    let v = View::default();
    assert_eq!(
        slow.poll(12990, &v, &open()),
        SlowAction::Pending(Pending {
            by_ms: 13000,
            retry_ms: 10
        })
    );
    assert_eq!(slow.poll(13000, &v, &open()), SlowAction::Silent);
    for h in [Harness::Pi, Harness::OpenCode] {
        assert!(Slow::begin(h, 0, 0, 0.0, &open()).is_none());
    }
    assert!(Slow::begin(Harness::ClaudeCode, 0, 0, 0.0, &Required::default()).is_none());
}

#[test]
fn request_tests_then_lint_once_with_shared_remaining_deadline_and_no_refinement_request() {
    let v = idle(0);
    let mut r = Required {
        open_tests: &[],
        open_lint: &[],
        refining: true,
        ..open()
    };
    let mut slow = Slow::begin(Harness::Antigravity, 0, 0, 3100.0, &r).unwrap();
    assert_eq!(
        slow.poll(0, &v, &r),
        SlowAction::Pending(Pending {
            by_ms: 3100,
            retry_ms: 250
        })
    );
    r.open_tests = &["pause", "slow", "slow"];
    assert_eq!(
        slow.poll(250, &v, &r),
        SlowAction::Request {
            groups: vec!["slow"],
            by_ms: 2250
        }
    );
    let mut v = v;
    v.revision = 7;
    assert_eq!(
        slow.poll(2250, &v, &open()),
        SlowAction::Request {
            groups: vec!["e2e", "lint"],
            by_ms: 3100
        }
    );
    assert_eq!(
        slow.poll(3099, &v, &open()),
        SlowAction::Pending(Pending {
            by_ms: 3100,
            retry_ms: 1
        })
    );
    let SlowAction::TakeTurn(hold) = slow.poll(3100, &v, &open()) else {
        panic!()
    };
    assert_eq!(hold.groups, ["slow", "e2e", "lint"]);
    assert_eq!(hold.waited_ms, Some(3100.0));
    assert_eq!(hold.revision, 7);
    assert!(hold.last);
    let after = [("unit", 3), ("b", 0), ("api", 2)];
    assert_eq!(
        hold.pending_before("e2e", &open(), false, &after),
        [("unit", 3), ("api", 2)]
    );
    assert!(hold.pending_before("e2e", &open(), true, &after).is_empty());
    assert!(
        hold.pending_before("lint", &open(), false, &after)
            .is_empty()
    );
    assert_eq!(
        hold.commands(&"cli".into()),
        [
            "cli run --slow --wait",
            "cli run e2e --wait",
            "cli run lint --wait"
        ]
    );
}

#[test]
fn zero_wait_names_unlisted_tests_but_lint_alone_never_waits_for_listing() {
    let v = idle(0);
    let tests = Required {
        open_tests: &[],
        open_lint: &[],
        refining: true,
        ..open()
    };
    let mut slow = Slow::begin(Harness::Codex, 0, 0, 0.0, &tests).unwrap();
    let SlowAction::TakeTurn(hold) = slow.poll(0, &v, &tests) else {
        panic!()
    };
    assert_eq!(hold.groups, ["e2e", "slow"]);
    let only_lint = Required {
        tests: &[],
        ..tests
    };
    let mut slow = Slow::begin(Harness::Codex, 0, 0, 0.0, &only_lint).unwrap();
    assert_eq!(slow.poll(0, &v, &only_lint), SlowAction::Silent);
}

#[test]
fn no_edit_rechecks_and_holds_rechecked_before_takeover() {
    let mut v = idle(0);
    v.edits = Edits {
        since: Some(0),
        registered_head: Some("a"),
        ..Default::default()
    };
    let mut slow = Slow::begin(Harness::Codex, 0, 0, 500.0, &open()).unwrap();
    assert_eq!(
        slow.poll(0, &v, &open()),
        SlowAction::ReadTree { by_ms: 1000 }
    );
    v.edits.clean_head = Some("a");
    assert_eq!(slow.poll(10, &v, &open()), SlowAction::Silent);
    v.edits.same_scanned_daemon = true;
    v.edits.clean_head = None;
    assert!(v.unchanged());
    v.revision = 1;
    let mut slow = Slow::begin(Harness::Codex, 0, 0, 500.0, &open()).unwrap();
    assert!(matches!(
        slow.poll(0, &v, &open()),
        SlowAction::Request { .. }
    ));
    v.holds = 1;
    assert_eq!(slow.poll(500, &v, &open()), SlowAction::Silent);
}

#[test]
fn requested_stop_excuses_open_not_found_failure_dead_daemon_keeps_group_remedy() {
    let mut v = idle(0);
    v.daemon = Daemon::StoppedByRequest;
    let mut r = open();
    let mut slow = Slow::begin(Harness::Codex, 0, 0, 50000.0, &r).unwrap();
    assert_eq!(slow.poll(0, &v, &r), SlowAction::Silent);
    r.untold_tests = &["manual", "slow"];
    r.untold_lint = &["lint"];
    let mut slow = Slow::begin(Harness::Codex, 0, 0, 50000.0, &r).unwrap();
    let SlowAction::TakeTurn(hold) = slow.poll(0, &v, &r) else {
        panic!()
    };
    assert!(matches!(hold.cause, Cause::Failed { .. }));
    assert_eq!(hold.groups, ["slow", "lint"]);
    v.daemon = Daemon::Down;
    v.endpoint = false;
    let mut slow = Slow::begin(Harness::Codex, 0, 0, 50000.0, &r).unwrap();
    for (now, state, by_ms) in [
        (0, Daemon::Down, 10000),
        (9999, Daemon::Starting, 50000),
        (15000, Daemon::Down, 25000),
    ] {
        v.daemon = state;
        assert_eq!(
            slow.poll(now, &v, &r),
            SlowAction::Pending(Pending {
                by_ms,
                retry_ms: 250
            })
        );
    }
    let SlowAction::TakeTurn(hold) = slow.poll(25000, &v, &r) else {
        panic!()
    };
    assert!(matches!(hold.cause, Cause::Open { .. }));
    assert_eq!(hold.groups, ["slow", "e2e", "lint"]);
}

#[test]
fn parked_state_owns_no_lane_and_no_poll_resets_the_original_budget() {
    let r = Required {
        tests: &["e2e"],
        refining: true,
        ..Default::default()
    };
    let v = idle(0);
    let mut parked = Vec::new();
    for _ in 0..8 {
        let mut slow = Slow::begin(Harness::Codex, 0, 0, 4_000_000.0, &r).unwrap();
        assert_eq!(
            slow.poll(0, &v, &r),
            SlowAction::Pending(Pending {
                by_ms: 3_540_000,
                retry_ms: 250
            })
        );
        parked.push(slow);
    }
    let mut ninth = Slow::begin(Harness::Codex, 0, 0, 0.0, &r).unwrap();
    assert!(matches!(ninth.poll(0, &v, &r), SlowAction::TakeTurn(_)));
    for mut slow in parked {
        assert_eq!(
            slow.poll(3_539_999, &v, &r),
            SlowAction::Pending(Pending {
                by_ms: 3_540_000,
                retry_ms: 1
            })
        );
        assert!(matches!(
            slow.poll(3_540_000, &v, &r),
            SlowAction::TakeTurn(_)
        ));
    }
    let mut delayed = Slow::begin(Harness::Codex, 0, 0, 4_000_000.0, &r).unwrap();
    assert_eq!(
        delayed.poll(3_599_900, &v, &r),
        SlowAction::Pending(Pending {
            by_ms: 3_600_000,
            retry_ms: 100
        })
    );
    assert_eq!(delayed.poll(3_600_000, &v, &r), SlowAction::Silent);
}

#[test]
fn sub_ms_wait_never_requests_and_keeps_the_configured_elapsed_bound() {
    let mut slow = Slow::begin(Harness::Codex, 0, 0, 0.5, &open()).unwrap();
    let v = idle(0);
    assert_eq!(
        slow.poll(0, &v, &open()),
        SlowAction::Pending(Pending {
            by_ms: 1,
            retry_ms: 1
        })
    );
    let SlowAction::TakeTurn(hold) = slow.poll(1, &v, &open()) else {
        panic!()
    };
    assert_eq!(hold.waited_ms, Some(0.5));
}
