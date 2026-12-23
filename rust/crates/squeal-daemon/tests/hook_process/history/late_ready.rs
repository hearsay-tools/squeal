//! 032-455: both sides of a late Ready, held by the daemon itself after bind
//! and before its writers. A launch held before exec has no endpoint at all;
//! that is `expired_start_cannot_claim_a_ready_unregistered_daemon`.
use super::*;
use squeal_daemon::consumers;

fn session_start(pair: &Pair<'_>) -> command::Call {
    assert!(!consumers::has_store(pair.scratch).unwrap());
    let mut call = pair.native(
        0,
        Harness::Codex,
        "session-start",
        crate::start(pair, "startup"),
        command::Sink::Capture,
    );
    pair.launcher.wait(1, &mut call);
    pair.launcher.release_held();
    call
}

fn silent(call: command::Call) {
    let out = call.finish();
    assert_eq!(
        (out.code, out.out.as_deref(), out.err.as_str()),
        (0, Some(""), "")
    );
}

fn starting(pair: &Pair<'_>) -> bool {
    socket::ping(pair.scratch, deadline()).is_ok_and(|p| p.lifecycle == Lifecycle::Starting)
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn held_past_the_handoff_takes_one_intent_then_validates_the_first_edit() {
    with_clone(|pair| {
        let call = session_start(pair);
        // The hook reaches its handoff with the endpoint bound and Starting.
        silent(call);
        // Still held after the hook exited: nothing can have registered.
        assert!(starting(pair));
        assert!(!consumers::has_store(pair.scratch).unwrap());
        pair.launcher.bound();
        // No join was possible while held, so only the intent check can pass:
        // `handed` refuses a join and `completed` an intent (unit test below).
        let d = pair.connect_started(1, 0);
        pair.produced(&d, 0, 0, 0);
        crate::remaining(pair, 0);
        pair.roots[0].edit("broken", "first-edit");
        pair.produced(&d, 0, 1, 1);
        crate::remaining(pair, 0);
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn released_before_the_handoff_joins_on_the_strict_path() {
    with_clone(|pair| {
        let call = session_start(pair);
        let end = deadline();
        crate::poll::until(end, 2, || starting(pair));
        pair.launcher.bound();
        silent(call);
        let d = pair.connect(1, 0);
        pair.produced(&d, 0, 0, 0);
        crate::remaining(pair, 0);
        pair.shutdown(d);
    });
}

// 032 D16 in the dev hook: one intent accepted by this exact Starting
// incarnation, a silent Prepare, then a silent completion before the
// deadline. The completion names the intent, never a registration id.
pub(super) fn handed(native: &[String], server: &str) -> bool {
    let [intended, prepare, completion] = native else {
        return false;
    };
    intended.starts_with(&format!("intended {server} "))
        && prepare.split_once(' ').map(|p| p.0) == Some("silent")
        && completion
            .strip_prefix(&format!("complete {server} intent Silent "))
            .and_then(|ns| ns.parse::<u64>().ok())
            .is_some_and(|ns| Duration::from_nanos(ns) < Duration::from_secs(2))
}

#[test]
fn an_intent_is_neither_a_join_nor_a_late_completion() {
    let intent = |prepare: &str, completion: &str| {
        vec![
            "intended a 1.9s".to_string(),
            format!("{prepare} 1.9s"),
            format!("complete {completion}"),
        ]
    };
    assert!(handed(&intent("silent", "a intent Silent 1999999999"), "a"));
    assert!(!handed(
        &intent("silent", "a intent Silent 2000000000"),
        "a"
    ));
    assert!(!handed(&intent("prepared", "a intent Silent 3000000"), "a"));
    assert!(!handed(&intent("fault", "a intent Silent 3000000"), "a"));
    assert!(!handed(&intent("silent", "a intent Output 3000000"), "a"));
    assert!(!handed(&intent("silent", "b intent Silent 3000000"), "a"));
    assert!(!handed(&intent("silent", "unjoined Silent 3000000"), "a"));
    // No completion: interrupted or watchdog.
    assert!(!handed(&intent("silent", "x")[..2], "a"));
    // The strict check never accepts an intent, nor this check a join.
    let reg = "b".repeat(32);
    let silent = intent("silent", "a intent Silent 3000000");
    assert!(!completed(&silent, "a", "intent"));
    assert!(!completed(&silent, "a", &reg));
    let joined = [
        format!("joined a {reg} 1ms"),
        "silent 2ms".to_string(),
        format!("complete a {reg} Silent 3000000"),
    ];
    assert!(completed(&joined, "a", &reg));
    assert!(!handed(&joined, "a"));
}

#[test]
fn only_a_starting_first_greeting_names_a_late_ready() {
    let mut pong = Pong {
        version: VERSION.into(),
        clone_id: "clone".into(),
        incarnation: "original".into(),
        lifecycle: Lifecycle::Starting,
    };
    assert!(late(&Ok(pong.clone())).starts_with("late Ready "));
    pong.lifecycle = Lifecycle::Ready;
    assert_eq!(late(&Ok(pong)), "");
    assert_eq!(late(&Err(io::ErrorKind::NotFound.into())), "");
}
