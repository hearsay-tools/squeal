//! 032-243: Claude asyncRewake across changes of owner. TS 0.1.811
//! claude-code/hooks/waiter.ts: only stderr carries the wake, exit 2.
use super::*;
use command::{Call, Sink};
use squeal_daemon::waiter_lock::{self, State as Lock};

#[path = "../endings/gate.rs"]
mod gate;

fn waiter(pair: &Pair<'_>, sink: Sink) -> Call {
    pair.native(0, ClaudeCode, "waiter", input(pair, "Stop"), sink)
}

fn silent(call: Call) {
    let out = call.finish();
    assert_eq!(
        (out.code, out.out.as_deref(), out.err.as_str()),
        (0, Some(""), "")
    );
}

fn state(pair: &Pair<'_>, pin: &Pin) -> Paid {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let row = consumers::candidates(tx, &pin.key().identity().worktree_id)?
            .into_iter()
            .find(|r| r.pin == *pin)
            .expect("lost original generation");
        assert_eq!(pin.harness(tx)?, ClaudeCode);
        assert!(context::owed(tx, pin)?.is_none());
        Ok(Paid {
            stamp: pin.turn_stamp(tx)?,
            idle: pin.turn(tx)?.idle,
            seen: row.last_seen_at,
            delivered: row.last_delivered_at,
        })
    })
    .unwrap()
}

fn pending(pair: &mut Pair<'_>) -> (Live, Pin, Paid) {
    let gate = gate::Gate::install(pair, r#""stop":{"waitMs":0}"#);
    let d = empty_start(pair);
    let out = pair
        .native(
            0,
            ClaudeCode,
            "session-start",
            start(pair, "resume"),
            Capture,
        )
        .finish();
    assert_eq!((out.code, out.err.as_str()), (0, ""));
    assert_eq!(out.out.unwrap(), context("SessionStart", HEADER));
    silent(pair.native(
        0,
        ClaudeCode,
        "user-prompt-submit",
        input(pair, "UserPromptSubmit"),
        Capture,
    ));
    let pin = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        pair.key(0, "session", "main").resolve(tx)
    })
    .unwrap()
    .unwrap();
    pair.roots[0].edit("broken", "idle");
    gate.entered();
    let running = pair.roots[0].until(&d.server, |v| v["files"][0]["phase"] == "running");
    silent(pair.native(0, ClaudeCode, "stop", input(pair, "Stop"), Capture));
    let before = state(pair, &pin);
    let idle = before.idle.as_ref().unwrap();
    assert_eq!(idle.revision, Some(1));
    let key = running["files"][0]["key"].as_js_str().unwrap();
    assert_eq!(
        idle.keys.as_deref().unwrap(),
        [("app\0x.test.mjs".into(), Some(key.clone()))]
    );
    gate.release();
    pair.produced(&d, 0, 1, 1);
    gate.once();
    (d, pin, before)
}

fn unchanged(pair: &Pair<'_>, pin: &Pin, before: &Paid) {
    let now = state(pair, pin);
    assert!(now.stamp == before.stamp && now.idle == before.idle);
    assert_eq!((now.seen, now.delivered), (before.seen, None));
    told(pair, pin, Outcome::Pass);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn peer_rejection_keeps_the_wake() {
    fixture::with_clone(|pair| {
        let (d, pin, before) = pending(pair);
        without_engine(pair, d, true, |pair| {
            let lost = waiter(pair, BrokenStderr).finish();
            assert_eq!((lost.code, lost.out.as_deref()), (2, Some("")));
            unchanged(pair, &pin, &before);
            let wake = waiter(pair, Capture).finish();
            assert_eq!((wake.code, wake.out.as_deref()), (2, Some("")));
            assert_eq!(wake.err, failure(true));
            let heard = state(pair, &pin);
            assert!(heard.stamp != before.stamp && heard.idle.is_none());
            assert_eq!(heard.delivered, Some(heard.seen));
            told(pair, &pin, Outcome::Fail);
            assert_eq!(
                waiter_lock::state(pair.scratch, pin.key()).unwrap(),
                Lock::Free
            );
        });
    });
}
