#[path = "slow_progress/reject.rs"]
mod reject;

use squeal_hooks::{Harness, stop::*};

fn offline() -> View<'static> {
    View {
        idle: true,
        handoff_ms: Some(100),
        daemon: Daemon::Down,
        ..View::default()
    }
}

fn open<'a>(groups: &'a [&'a str]) -> Required<'a> {
    Required {
        tests: &["a", "b"],
        open_tests: groups,
        ..Required::default()
    }
}

#[test]
fn first_arrival_does_not_repeat_skipped_names_or_restart_the_group_clock() {
    for (at, first, next, by_ms) in [
        (100, "a", "b", 500),
        (100, "b", "a", 500),
        (350, "a", "b", 750),
    ] {
        let both = open(&["a", "b"]);
        let mut original = Slow::begin(Harness::Codex, 0, 0, 400., &both).unwrap();
        assert!(matches!(
            original.poll(at, &offline(), &open(&[first])),
            SlowAction::Pending(_)
        ));
        let progress = original.clone().into_progress().unwrap();
        let mut live = View {
            turn: 7,
            endpoint: true,
            daemon: Daemon::Up,
            ..offline()
        };
        let mut moved = progress
            .restore(Harness::Codex, 0, 400., 400, &live, &both)
            .unwrap();
        let expected = SlowAction::Request {
            groups: vec![next],
            by_ms,
        };
        for (slow, turn) in [(&mut original, 0), (&mut moved, 7)] {
            live.turn = turn;
            assert_eq!(slow.poll(400, &live, &both), expected);
            if by_ms > 500 {
                assert_eq!(
                    slow.poll(500, &live, &both),
                    SlowAction::Pending(Pending {
                        by_ms,
                        retry_ms: 250
                    })
                );
            }
            assert!(matches!(
                slow.poll(by_ms, &live, &both),
                SlowAction::TakeTurn(Hold {
                    waited_ms: Some(400.),
                    ..
                })
            ));
        }
    }
}

fn begin(wait_ms: f64) -> Slow {
    Slow::begin(Harness::Codex, 0, 0, wait_ms, &open(&[])).unwrap()
}

fn resume(slow: Slow, wait_ms: f64, now: u64) -> Slow {
    slow.into_progress()
        .unwrap()
        .restore(Harness::Codex, 0, wait_ms, now, &offline(), &open(&[]))
        .unwrap()
}

#[test]
fn continuous_down_and_interrupted_down_keep_distinct_origins() {
    let r = open(&["a"]);
    for interrupted in [false, true] {
        let mut original = begin(20000.);
        original.poll(100, &offline(), &r);
        if interrupted {
            let starting = View {
                daemon: Daemon::Starting,
                ..offline()
            };
            original.poll(9850, &starting, &r);
        }
        let moved = resume(original.clone(), 20000., 10100);
        for mut machine in [original, moved] {
            if interrupted {
                assert_eq!(
                    machine.poll(10100, &offline(), &r),
                    SlowAction::Pending(Pending {
                        by_ms: 20100,
                        retry_ms: 250
                    })
                );
            }
            let elapsed = if interrupted { 20000 } else { 10000 };
            let SlowAction::TakeTurn(hold) = machine.poll(100 + elapsed, &offline(), &r) else {
                panic!()
            };
            assert_eq!(hold.waited_ms, Some(elapsed as f64));
        }
    }
}

#[test]
fn read_tree_is_already_issued_but_group_time_starts_after_git() {
    let r = open(&["a"]);
    let mut dirty = offline();
    dirty.edits = Edits {
        since: Some(0),
        registered_head: Some("A"),
        ..Edits::default()
    };
    let mut original = begin(400.5);
    assert_eq!(
        original.poll(100, &dirty, &r),
        SlowAction::ReadTree { by_ms: 1100 }
    );
    assert_eq!(original.accepted_handoff(), Some(100));
    let progress = original.clone().into_progress().unwrap();
    assert!(matches!(
        progress.phase,
        SlowPhase::ReadTree { handoff_ms: 100 }
    ));
    let moved = progress
        .restore(Harness::Codex, 0, 400.5, 900, &dirty, &r)
        .unwrap();
    for mut machine in [original, moved] {
        dirty.edits.clean_head = Some("A");
        assert_eq!(machine.clone().poll(900, &dirty, &r), SlowAction::Silent);
        dirty.edits.clean_head = None;
        assert_eq!(
            machine.poll(900, &dirty, &r),
            SlowAction::Pending(Pending {
                by_ms: 1301,
                retry_ms: 250
            })
        );
        assert!(matches!(
            machine.poll(1301, &dirty, &r),
            SlowAction::TakeTurn(Hold {
                waited_ms: Some(400.5),
                ..
            })
        ));
    }
}

#[test]
fn late_arrival_preserves_inner_deadlines_and_rechecks_instead_of_deciding() {
    let r = open(&["a"]);
    let mut waiting = begin(400.);
    let missing = View::default();
    waiting.poll(100, &missing, &r);
    let mut almost = resume(waiting.clone(), 400., 2999);
    assert_eq!(
        almost.poll(2999, &missing, &r),
        SlowAction::Pending(Pending {
            by_ms: 3000,
            retry_ms: 1
        })
    );
    // The stamp, not the arrival, must fall inside the handoff window.
    let mut late = resume(waiting, 400., 4000);
    assert_eq!(late.clone().poll(4000, &missing, &r), SlowAction::Silent);
    assert_eq!(
        late.poll(4000, &offline(), &r),
        SlowAction::Pending(Pending {
            by_ms: 4400,
            retry_ms: 250
        })
    );

    let mut original = begin(400.);
    original.poll(100, &offline(), &r);
    let moved = resume(original.clone(), 400., 600);
    for mut machine in [original, moved] {
        assert_eq!(
            machine.clone().poll(600, &offline(), &open(&[])),
            SlowAction::Silent
        );
        assert!(matches!(
            machine.poll(600, &offline(), &r),
            SlowAction::TakeTurn(Hold {
                waited_ms: Some(400.),
                ..
            })
        ));
    }
}

#[test]
fn sub_ms_and_outer_deadlines_survive_transfer() {
    let r = open(&["a"]);
    let mut fractional = begin(0.5);
    fractional.poll(100, &offline(), &r);
    let mut moved = resume(fractional, 0.5, 100);
    let live = View {
        endpoint: true,
        ..offline()
    };
    assert_eq!(
        moved.poll(100, &live, &r),
        SlowAction::Pending(Pending {
            by_ms: 101,
            retry_ms: 1
        })
    );
    assert!(matches!(
        moved.poll(101, &live, &r),
        SlowAction::TakeTurn(Hold {
            waited_ms: Some(0.5),
            ..
        })
    ));
    let mut delayed = begin(5000.);
    delayed.poll(3_599_900, &offline(), &r);
    let mut moved = resume(delayed, 5000., 3_599_990);
    assert_eq!(
        moved.poll(3_599_990, &live, &open(&["b"])),
        SlowAction::Request {
            groups: vec!["b"],
            by_ms: 3_600_000
        }
    );
    assert_eq!(moved.poll(3_600_000, &live, &r), SlowAction::Silent);
}

#[test]
fn refinement_spends_nothing_and_mixed_lint_names_share_the_request_window() {
    let mut r = Required {
        tests: &["tests"],
        lint: &["lint"],
        refining: true,
        ..Required::default()
    };
    let mut s = Slow::begin(Harness::Antigravity, 5000, 0, 5000., &r).unwrap();
    let mut v = View {
        handoff_ms: Some(3000),
        ..offline()
    };
    s.poll(5100, &v, &r);
    let before = s.clone().into_progress().unwrap();
    assert!(matches!(&before.phase,SlowPhase::Groups{asked,..} if asked.is_empty()));
    let mut first = before
        .restore(Harness::Antigravity, 5000, 5000., 5200, &v, &r)
        .unwrap();
    r.open_lint = &["lint"];
    s.poll(5200, &v, &r);
    let after = s.into_progress().unwrap();
    v.endpoint = true;
    assert_eq!(
        first.poll(5200, &v, &r),
        SlowAction::Request {
            groups: vec!["lint"],
            by_ms: 7200
        }
    );
    let mut later = after
        .restore(Harness::Antigravity, 5000, 5000., 5300, &v, &r)
        .unwrap();
    r.open_tests = &["tests"];
    assert_eq!(
        later.poll(5300, &v, &r),
        SlowAction::Request {
            groups: vec!["tests"],
            by_ms: 7300
        }
    );
}

#[test]
fn a_restored_peer_can_change_local_turn_until_binding_but_never_export_again() {
    let mut slow = begin(400.);
    slow.poll(100, &offline(), &open(&["a"]));
    let peer = resume(slow, 400., 200).rebind_unbound(6, false).unwrap();
    assert!(peer.clone().into_progress().is_none());
    let mut live = peer.clone().rebind_unbound(7, true).unwrap();
    assert!(live.clone().rebind_unbound(8, false).is_none());
    let view = View {
        turn: 7,
        endpoint: true,
        ..offline()
    };
    assert_eq!(
        live.poll(400, &view, &open(&["a", "b"])),
        SlowAction::Request {
            groups: vec!["b"],
            by_ms: 500
        }
    );
    let mut polled = peer.clone();
    polled.poll(300, &View { turn: 6, ..view }, &open(&["a"]));
    assert!(polled.rebind_unbound(7, true).is_none());
    let mut done = peer;
    done.poll(
        500,
        &View {
            turn: 6,
            ..offline()
        },
        &open(&["a"]),
    );
    assert!(done.rebind_unbound(7, false).is_none());
}
