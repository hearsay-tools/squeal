//! Compare a late waiting entry with both entries running on the same edit.
use super::*;
use command::Sink;
use squeal_daemon::socket::Refusal;
use squeal_hooks::{Action, Answer, Event, Hook, Prepare, Reply};

const REQUIRED: &str =
    r#""stop":{"slowWaitMs":12000},"checks":[{"name":"suite","runner":"nodeTest","at":"stop"}]"#;

fn stop(pair: &Pair<'_>, entry: &str, sink: Sink) -> Call {
    pair.native(0, Codex, entry, event(pair, Codex, "Stop"), sink)
}

fn edit(pair: &Pair<'_>, d: &Live, gate: &gate::Gate) {
    let root = &pair.roots[0];
    root.edit("broken", "required");
    pair.asked(d, 0);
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
#[ignore = "needs both explicit Node pins and Linux subreaper"]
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

#[derive(Clone, Copy)]
enum Overlap {
    Accept,
    Reject,
    Prompt,
}

fn concurrent(scenario: Overlap) {
    fixture::with_clone(|pair| {
        let gate = gate::Gate::install(pair, REQUIRED);
        let d = empty_start(pair);
        let pin = register(pair, Codex);
        edit(pair, &d, &gate);
        // Unlike after_result, observe the first Slow record while the JS
        // producer cannot finish. No timing assumption about the 500 ms grace.
        assert!(!state(pair, &pin).recorded);
        let sink = if matches!(scenario, Overlap::Reject) {
            Broken
        } else {
            Capture
        };
        let mut slow = stop(pair, "stop-slow", sink);
        gate::until(|| state(pair, &pin).recorded);
        slow.assert_running();
        let before = handoff(pair, &pin);
        let prompted = if matches!(scenario, Overlap::Prompt) {
            slow.assert_running();
            assert_eq!(stdout(prompt(pair, Codex)), "");
            let next = state(pair, &pin);
            // ResetPrompt advances a durable counter, not a millisecond clock.
            // A refused prior can also give empty stdout, before that reset.
            assert!(next.stamp != before.stamp, "prompt did not rotate the turn");
            assert!(next.turn.idle.is_none(), "prompt left Fast's handoff idle");
            assert_eq!(next.turn.holds, 0);
            Some(next)
        } else {
            None
        };
        gate.release();
        pair.produced(&d, 0, 1, 1);
        match scenario {
            Overlap::Accept => accepted(pair, &pin, &before, slow),
            Overlap::Reject => rejected(pair, &pin, &before, slow),
            Overlap::Prompt => {
                let next = prompted.unwrap();
                assert_eq!(stdout(slow), "");
                assert!(state(pair, &pin) == next);
                owed(pair, &pin, &next);
            }
        }
        gate.once();
        pair.shutdown(d);
    });
}

fn rejected(pair: &Pair<'_>, pin: &Pin, before: &State, slow: Call) {
    let lost = slow.finish();
    assert_eq!((lost.code, lost.out, lost.err), (0, None, String::new()));
    // Slow claims and counts before writing. Only the view remains unpaid.
    let taken = state(pair, pin);
    assert_eq!(taken.turn.holds, 1);
    assert!(taken.stamp != before.stamp && taken.turn.idle.is_none());
    assert!(!taken.told_failure && taken.delivered == before.delivered);
    assert_eq!(stdout(stop(pair, "stop-slow", Capture)), "");
    assert!(state(pair, pin) == taken);
    owed(pair, pin, &taken);
}

fn owed(pair: &Pair<'_>, pin: &Pin, before: &State) {
    assert_eq!(
        stdout(prompt(pair, Codex)),
        context_json(Codex, "UserPromptSubmit", &failure('.'))
    );
    let paid = delivered(pair, pin, before);
    assert_eq!(paid.turn.holds, 0);
    assert_eq!(stdout(prompt(pair, Codex)), "");
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn required_group() {
    concurrent(Overlap::Accept);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn rejected_group_takes_turn_but_leaves_news() {
    concurrent(Overlap::Reject);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn cancelled_by_prompt() {
    concurrent(Overlap::Prompt);
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn first_poll_rotates_once_then_holds_on_the_new_nonce() {
    use std::time::{SystemTime, UNIX_EPOCH};
    fixture::with_clone(|pair| {
        let gate = gate::Gate::install(pair, REQUIRED);
        let d = empty_start(pair);
        let pin = register(pair, Codex);
        edit(pair, &d, &gate);
        // Drive tag 9 directly so the shell cannot hide a rejected poll.
        let send = |action| {
            pair.hook(
                &d,
                Hook {
                    harness: Codex,
                    session: "session".into(),
                    agent: "main".into(),
                    action,
                },
            )
        };
        let slow = Action::Prepare(Box::new(Prepare {
            generation: Some(pin.generation().clone()),
            started_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64,
            process: None,
            command: "squeal".into(),
            skill: None,
            event: Event::StopSlow { guarded: false },
        }));
        let Reply::Pending { wait: first, .. } = send(slow).unwrap() else {
            panic!("Slow did not park")
        };
        let before = handoff(pair, &pin);
        let Reply::Pending {
            wait: next,
            retry_ms: 1,
        } = send(Action::Poll(first.clone())).unwrap()
        else {
            panic!("expected a poll after Groups")
        };
        assert!(next != first);
        assert!(matches!(
            send(Action::Poll(first.clone())),
            Err(Refusal::Conflict)
        ));
        assert!(matches!(
            send(Action::Cancel(first)),
            Err(Refusal::Conflict)
        ));
        assert!(state(pair, &pin) == before);
        gate.release();
        pair.produced(&d, 0, 1, 1);
        let Reply::Answer {
            generation: Some(g),
            report: Some(report),
            answer: Answer::Block(text),
        } = send(Action::Poll(next.clone())).unwrap()
        else {
            panic!("expected terminal hold")
        };
        assert!(&g == pin.generation());
        assert!(
            text.as_str()
                .unwrap()
                .contains("1 check fails: [app] x.test.mjs > linked")
        );
        assert!(matches!(send(Action::Poll(next)), Err(Refusal::Conflict)));
        let vote = Action::Verdict {
            report,
            accepted: true,
        };
        assert!(send(vote.clone()).unwrap().matches_control(&vote));
        let paid = delivered(pair, &pin, &before);
        assert_eq!(paid.turn.holds, 1);
        assert!(paid.stamp != before.stamp);
        gate.once();
        pair.shutdown(d);
    });
}
