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
