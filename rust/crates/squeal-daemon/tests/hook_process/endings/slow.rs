//! Compare a late waiting entry with both entries running on the same edit.
use super::*;
use command::Sink;

const REQUIRED: &str =
    r#""stop":{"slowWaitMs":12000},"checks":[{"name":"suite","runner":"nodeTest","at":"stop"}]"#;

fn stop(pair: &Pair<'_>, entry: &str, sink: Sink) -> Call {
    pair.native(0, Codex, entry, event(pair, Codex, "Stop"), sink)
}

fn edit(pair: &Pair<'_>, d: &Live, gate: &gate::Gate) {
    let root = &pair.roots[0];
    root.edit("broken", "required");
    gate.entered();
    let edited = root.until(&d.server, |v| {
        v["observation"]["revision"] == 1 && v["observation"]["ready"].as_bool() == Some(true)
    });
    assert_eq!(edited["files"][0]["current"].as_bool(), Some(false));
    assert_eq!(edited["files"][0]["phase"], "running");
}

fn handoff(pair: &Pair<'_>, pin: &Pin) -> State {
    let active = state(pair, pin);
    assert!(active.recorded && active.turn.idle.is_none());
    assert_eq!(stdout(stop(pair, "stop", Capture)), "");
    let ended = state(pair, pin);
    let idle = ended.turn.idle.as_ref().expect("fast did not end the turn");
    assert!(idle.handoff_at.is_some());
    assert_eq!(idle.revision, Some(1));
    assert_eq!(ended.turn.holds, 0);
    assert!(active.stamp == ended.stamp && !ended.told_failure);
    ended
}

fn accepted(pair: &Pair<'_>, pin: &Pin, before: &State, slow: Call) {
    let reason = format!("Squeal policy checks puts the suite group at stop and the suite group ran at revision 1: 1 check fails: [app] x.test.mjs > linked.
This is Stop's last hold this turn: no later Stop in it waits for the suite group, and `squeal run suite --wait` runs it and waits for its results.\n\n{}{CURRENT}",failure(':'));
    let out = stdout(slow);
    let result = state(pair, pin);
    assert_eq!(
        out,
        to_string(&object! {"decision"=>"block","reason"=>reason}),
        "holds={}, idle={}, unchanged={}, paid={}",
        result.turn.holds,
        result.turn.idle.is_some(),
        result == *before,
        result.told_failure
    );
    let after = delivered(pair, pin, before);
    assert_eq!(after.turn.holds, 1);
    assert!(after.stamp != before.stamp);
    for entry in ["stop-slow", "stop"] {
        assert_eq!(stdout(stop(pair, entry, Capture)), "");
        assert_eq!(state(pair, pin).turn.holds, 1);
    }
    assert_eq!(stdout(prompt(pair, Codex)), "");
    assert_eq!(state(pair, pin).turn.holds, 0);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn after_result() {
    fixture::with_clone(|pair| {
        let gate = gate::Gate::install(pair, REQUIRED);
        let d = empty_start(pair);
        let pin = register(pair, Codex);
        // Prime this exact generation's waiting record on the unchanged tree.
        for entry in ["stop", "stop-slow"] {
            assert_eq!(stdout(stop(pair, entry, Capture)), "");
        }
        assert!(state(pair, &pin).recorded);
        assert_eq!(stdout(prompt(pair, Codex)), "");
        edit(pair, &d, &gate);
        let before = handoff(pair, &pin);
        gate.release();
        pair.produced(&d, 0, 1, 1);
        accepted(pair, &pin, &before, stop(pair, "stop-slow", Capture));
        gate.once();
        pair.shutdown(d);
    });
}
