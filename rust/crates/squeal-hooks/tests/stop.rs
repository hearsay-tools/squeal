use squeal_hooks::{Harness, stop::*};

#[test]
fn prompt_then_idle_in_the_same_ms_fences_the_old_slow_hold() {
    let mut view = View {
        turn: 1,
        idle: true,
        handoff_ms: Some(10_000),
        ..View::default()
    };
    let required = Required {
        tests: &["e2e"],
        refining: true,
        ..Required::default()
    };
    let mut slow = Slow::begin(Harness::Codex, 10_000, 1, 500.0, &required).unwrap();
    assert!(matches!(
        slow.poll(10_000, &view, &required),
        SlowAction::Pending(_)
    ));
    view.turn = 2;
    assert_eq!(slow.poll(10_500, &view, &required), SlowAction::Silent);
}

#[path = "stop/fast.rs"]
mod fast;

#[path = "stop/idle.rs"]
mod idle;

#[path = "stop/slow.rs"]
mod slow;

#[test]
fn two_entries_split_the_first_stop_with_and_without_news() {
    use squeal_hooks::Event;
    for news in [true, false] {
        let event = Event::Stop {
            active: false,
            guarded: false,
        };
        let Entry::Fast(mut fast) = enter(Harness::ClaudeCode, &event, true, 4, 0, 0.0) else {
            panic!()
        };
        let r = Required {
            tests: &["e2e"],
            open_tests: &["e2e"],
            ..Default::default()
        };
        let mut v = View {
            turn: 4,
            ..Default::default()
        };
        let mut read = FastRead::default();
        assert!(matches!(
            fast.poll(0, &v, &r, &read),
            FastAction::Pending(_)
        ));
        let mut slow = Slow::begin(Harness::ClaudeCode, 150, 4, 300.0, &r).unwrap();
        read.recorded = true;
        assert!(matches!(slow.poll(150, &v, &r), SlowAction::Pending(_)));
        assert_eq!(
            fast.poll(150, &v, &r, &read),
            FastAction::PrepareNews { register: false }
        );
        read.news = news;
        match fast.poll(150, &v, &r, &read) {
            FastAction::End(end) => {
                assert!(!news && end.handoff);
                v.idle = true;
                v.handoff_ms = Some(150);
                assert!(matches!(slow.poll(400, &v, &r), SlowAction::Pending(_)));
                assert!(matches!(slow.poll(700, &v, &r), SlowAction::TakeTurn(_)));
                v.holds = Take::Hold.holds(v.holds);
            }
            FastAction::Speak(report) => {
                assert!(news && !report.count_hold && report.reasons.is_empty());
                assert_eq!(slow.poll(3150, &v, &r), SlowAction::Silent);
            }
            _ => panic!(),
        }
        assert_eq!(v.holds, u64::from(!news));
    }
}

#[test]
fn group_progress_is_rechecked_before_budget_expiry_and_pass_stays_silent() {
    let mut v = View {
        idle: true,
        handoff_ms: Some(0),
        ..Default::default()
    };
    let mut r = Required {
        tests: &["e2e"],
        open_tests: &["e2e"],
        ..Default::default()
    };
    let mut slow = Slow::begin(Harness::Codex, 0, 0, 500.0, &r).unwrap();
    assert!(matches!(slow.poll(0, &v, &r), SlowAction::Pending(_)));
    v.revision += 1;
    r.untold_tests = &["e2e"];
    assert!(matches!(slow.poll(250, &v, &r), SlowAction::Pending(_)));
    v.revision += 1;
    r.open_tests = &[];
    r.untold_tests = &[];
    assert_eq!(slow.poll(500, &v, &r), SlowAction::Silent);
}
