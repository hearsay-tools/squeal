//! 032-545: the stable release records newer results in the same store and
//! leaves the Rust proof alone. Normal after a rollback and a new upgrade.
use super::*;

/// What stable's sink changes for x.test.mjs: every state row, never the
/// `dev.results.` proof.
fn stable_records(pair: &Pair<'_>, sql: &'static str) {
    let db = rusqlite::Connection::open(pair.scratch.database(StoreKind::Main).unwrap()).unwrap();
    db.execute_batch(sql).unwrap();
}

fn hook(pair: &Pair<'_>, entry: &str, payload: Value) -> String {
    let out = pair.native(0, Codex, entry, payload, Capture).finish();
    assert_eq!((out.code, out.err.as_str()), (0, ""), "{entry}");
    out.out.unwrap()
}

fn post(pair: &Pair<'_>) -> String {
    let mut payload = input(pair, "PostToolUse");
    let Value::Object(o) = &mut payload else {
        unreachable!()
    };
    o.insert("tool_name", "apply_patch");
    hook(pair, "post-tool-use", payload)
}

/// A new daemon's start answers and its run writes the proof again.
fn restart(
    pair: &mut Pair<'_>,
    n: usize,
    session: &str,
    revision: i64,
    fail: i64,
) -> (Live, String) {
    let payload = inputs::session_start(session, pair.roots[0].name(), "startup");
    let mut call = pair.native(0, Codex, "session-start", payload, Capture);
    pair.launcher.wait(n, &mut call);
    pair.launcher.release();
    let out = call.finish();
    assert_eq!((out.code, out.err.as_str()), (0, ""));
    let d = pair.connect(n, 0);
    pair.produced(&d, 0, revision, fail);
    (d, out.out.unwrap())
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn a_newer_stable_failure_over_a_pass_proof() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        hook(
            pair,
            "session-start",
            inputs::session_start("session", pair.roots[0].name(), "startup"),
        );
        pair.shutdown(d);
        stable_records(pair, "UPDATE main.known_states SET outcome='fail',fingerprint='stable',
            summary='stable failure',origin_kind='own' WHERE check_id=(SELECT id FROM checks WHERE full_name='linked')");
        let (d, text) = restart(pair, 2, "later", 0, 0);
        assert!(!text.contains("all 1 test file is current"), "{text}");
        assert_eq!(post(pair), "", "told pass, verified pass");
        pair.roots[0].edit("broken", "after");
        pair.produced(&d, 0, 1, 1);
        assert!(post(pair).contains("PASS -> FAIL"));
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn a_newer_stable_pass_over_a_failure_proof() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        hook(
            pair,
            "session-start",
            inputs::session_start("session", pair.roots[0].name(), "startup"),
        );
        pair.roots[0].edit("broken", "before");
        pair.produced(&d, 0, 1, 1);
        assert!(post(pair).contains("PASS -> FAIL"));
        pair.shutdown(d);
        stable_records(
            pair,
            "UPDATE main.known_states SET outcome='pass',fingerprint=NULL,summary=NULL",
        );
        let (d, text) = restart(pair, 2, "later", 1, 1);
        assert!(text.contains("0 of 1 test file is current"), "{text}");
        assert_eq!(post(pair), "", "still the same failure");
        pair.roots[0].edit("good", "fix");
        pair.produced(&d, 0, 2, 0);
        assert!(post(pair).contains("FAIL -> PASS"));
        pair.shutdown(d);
    });
}
