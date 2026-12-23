use super::*;

#[test]
fn child_leaves_before_wait_and_can_block_once_without_spending_main_holds() {
    for active in [true, false] {
        let event = Event::SubagentStop {
            active,
            fork: false,
        };
        assert!(matches!(
            enter(Harness::Codex, &event, false, 0, 0, 0.0),
            Entry::Skip
        ));
        let Entry::Fast(mut f) = enter(Harness::Codex, &event, true, 0, 0, 0.0) else {
            panic!()
        };
        assert!(f.mark_leaving() && f.ensure_if_stale());
        let read = FastRead {
            recorded: true,
            news: true,
            ..Default::default()
        };
        let v = View::default();
        assert!(matches!(
            f.poll(0, &v, &open(), &read),
            FastAction::PrepareNews { .. }
        ));
        let action = f.poll(0, &v, &open(), &read);
        if active {
            assert_eq!(action, FastAction::Unregister);
        } else {
            let FastAction::Speak(report) = action else {
                panic!()
            };
            assert!(
                report.clear_leaving && !report.unregister && !report.count_hold && report.news
            );
        }
    }
}

#[test]
fn first_only_reasons_in_order_required_lint_still_holds_on_continuation() {
    let read = FastRead {
        recorded: true,
        news: true,
        block_known: true,
        current_failure: true,
        require_full: true,
        complexity_blocking: true,
        newly_over: true,
        other_lint_failure: true,
        ..Default::default()
    };
    let r = Required {
        lint: &["lint"],
        blocking_lint: true,
        ..Default::default()
    };
    let v = View::default();
    for active in [false, true] {
        let mut f = fast(Harness::ClaudeCode, active, 0.0);
        assert!(matches!(
            f.poll(1000, &v, &r, &read),
            FastAction::PrepareNews { .. }
        ));
        let FastAction::Speak(report) = f.poll(1000, &v, &r, &read) else {
            panic!()
        };
        assert!(report.news && report.count_hold);
        if active {
            assert!(matches!(&report.reasons[..], [Reason::Required(_)]));
        } else {
            assert!(matches!(
                &report.reasons[..],
                [
                    Reason::CurrentFailures,
                    Reason::FullSuite,
                    Reason::Required(_),
                    Reason::Code,
                    Reason::Lint
                ]
            ));
        }
    }
}

#[test]
fn unedited_or_stopped_exempts_open_work_only_and_stopped_advice_rides_news() {
    let mut v = View {
        revision: 3,
        edits: Edits {
            since: Some(3),
            registered_head: Some("a"),
            ..Default::default()
        },
        ..Default::default()
    };
    for stopped in [false, true] {
        let mut f = fast(Harness::Pi, false, 0.0);
        let read = FastRead {
            news: true,
            block_known: true,
            current_failure: false,
            ..Default::default()
        };
        assert_eq!(
            f.poll(2000, &v, &open(), &read),
            FastAction::ReadTree { by_ms: 2250 }
        );
        v.edits.clean_head = Some(if stopped { "b" } else { "a" });
        if stopped {
            v.daemon = Daemon::StoppedByRequest;
        }
        assert!(matches!(
            f.poll(2100, &v, &open(), &read),
            FastAction::PrepareNews { .. }
        ));
        let FastAction::Speak(report) = f.poll(2100, &v, &open(), &read) else {
            panic!()
        };
        assert!(!report.count_hold && report.reasons.is_empty());
        assert_eq!(report.stopped_notice, stopped);
        assert_eq!(
            report.stopped_command(&"cli".into()),
            stopped.then(|| "cli start".into())
        );
    }
}

#[test]
fn unregistered_main_reports_only_registration_failures_and_quiet_skips() {
    let event = Event::Stop {
        active: false,
        guarded: false,
    };
    let v = View::default();
    for known in [false, true] {
        let Entry::Fast(mut f) = enter(Harness::Codex, &event, false, 0, 0, 0.0) else {
            panic!()
        };
        let read = FastRead {
            news: true,
            registration_failures: known,
            ..Default::default()
        };
        let r = Required::default();
        assert_eq!(
            f.poll(0, &v, &r, &read),
            FastAction::PrepareNews { register: true }
        );
        assert_eq!(
            matches!(f.poll(0, &v, &r, &read), FastAction::Speak(_)),
            known
        );
    }
    let quiet = Event::Stop {
        active: true,
        guarded: false,
    };
    assert!(matches!(
        enter(Harness::Codex, &quiet, false, 0, 0, 0.0),
        Entry::Skip
    ));
}

#[test]
fn end_only_guards_continuations_and_forks() {
    let guarded = Event::Stop {
        active: false,
        guarded: true,
    };
    assert!(matches!(
        enter(Harness::Antigravity, &guarded, true, 0, 0, 0.0),
        Entry::End {
            pending_only: false
        }
    ));
    let continued = Event::EndTurn {
        continued: true,
        stop: None,
    };
    assert!(matches!(
        enter(Harness::OpenCode, &continued, true, 0, 0, 0.0),
        Entry::End { pending_only: true }
    ));
    let fork = Event::SubagentStop {
        active: false,
        fork: true,
    };
    assert!(matches!(
        enter(Harness::ClaudeCode, &fork, true, 0, 0, 0.0),
        Entry::Unregister
    ));
}
