//! 032-210: native immediate calls after the target engine has gone.
//! Codex 0.1.811: shared/{prompt,before-tool,deny,deliver}, codex/handlers.
use super::*;
use squeal_engine::outcomes::Outcome;
use squeal_json::{array, to_string};
use std::fs;

#[path = "history/arrival.rs"]
mod arrival;
#[path = "history/attribution.rs"]
mod attribution;
#[path = "history/first.rs"]
mod first;
#[path = "history/idle.rs"]
mod idle;
#[path = "history/limits.rs"]
mod limits;
#[path = "history/peer_stop.rs"]
mod peer_stop;
#[path = "history/registration.rs"]
mod registration;
#[path = "history/stop.rs"]
mod stop;
#[path = "history/waiting.rs"]
mod waiting;

const HEADER: &str = "SQUEAL · registered at revision 0\nKnown failures: 0; all 1 test file is current (run on the files as they are now).";

pub(super) fn failure(linked: bool) -> String {
    // TS delivery/closure.ts: the peer published the latest closure at a different key.
    let attribution = if linked {
        ""
    } else {
        "\n      its imports include files changed here since this session started: helper.mjs"
    };
    format!("SQUEAL · 1 check changed (1 test) at revision 1
Revision 1 (changed helper.mjs). No daemon is running; results are as of revision 1. No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 1, stale
      fixed diagnostic
      at x.test.mjs:26:33{attribution}

Full output: squeal why '[app] x.test.mjs > linked'")
}

fn input(pair: &Pair<'_>, name: &str) -> Value {
    object! {"session_id"=>"session", "hook_event_name"=>name, "cwd"=>pair.roots[0].name()}
}

fn context(name: &str, text: &str) -> String {
    to_string(
        &object! {"hookSpecificOutput"=>object!{"hookEventName"=>name,"additionalContext"=>text}},
    )
}

#[track_caller]
fn check(pair: &Pair<'_>, entry: &str, payload: Value, expected: &str) {
    let out = pair.native(0, Codex, entry, payload, Capture).finish();
    assert_eq!(out.code, 0);
    assert_eq!(out.err, "");
    assert_eq!(out.out.unwrap(), expected, "{entry}");
}

fn peer(pair: &mut Pair<'_>, d: &Live) -> Pin {
    let payload = object! {
        "session_id"=>"peer", "hook_event_name"=>"SessionStart",
        "cwd"=>pair.roots[1].name(), "source"=>"startup"
    };
    lost_live(pair, 1, Codex, "session-start", payload);
    pair.bind(d, 1);
    pair.produced(d, 1, 0, 0);
    debt(pair, &pair.key(1, "peer", "main"), Codex, true, false)
}

fn peer_intact(pair: &Pair<'_>, d: &Live, pin: &Pin) {
    assert!(debt(pair, pin.key(), Codex, true, false) == *pin);
    pair.roots[1].edit("broken", "survivor");
    pair.produced(d, 1, 1, 1);
}

// Keep the clone but retire the target, or require actual exit and lifetime release.
fn without_engine(pair: &mut Pair<'_>, d: Live, linked: bool, test: impl FnOnce(&Pair<'_>)) {
    let launches = pair.launcher.launches();
    if linked {
        pair.unregister(&d, 0);
        let pin = peer(pair, &d);
        test(pair);
        let stats = pair.stats(&d);
        let roots = stats["roots"].as_array().unwrap();
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0]["registration"], pair.roots[1].reg.as_str());
        peer_intact(pair, &d, &pin);
        pair.shutdown(d);
    } else {
        pair.shutdown(d);
        test(pair);
    }
    assert_eq!(pair.launcher.launches(), launches);
}

struct Paid {
    stamp: consumers::TurnStamp,
    idle: Option<consumers::Idle>,
    seen: i64,
    delivered: Option<i64>,
}

fn paid(pair: &Pair<'_>, pin: &Pin, revision: i64) -> Paid {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let row = consumers::candidates(tx, &pin.key().identity().worktree_id)?
            .into_iter()
            .find(|r| r.pin == *pin)
            .expect("lost original generation");
        assert_eq!(pin.harness(tx)?, Codex);
        assert!(context::owed(tx, pin)?.is_none());
        for slot in [
            Slot::RegistrationOwed,
            Slot::TestCommandDenied,
            Slot::StopWait,
            Slot::Uncovered,
        ] {
            assert!(pin.read(tx, slot)?.stored().is_none());
        }
        assert_eq!(
            pin.read(tx, Slot::Revision)?.stored(),
            Some(&revision.into())
        );
        let turn = pin.turn(tx)?;
        assert_eq!(turn.holds, 0);
        Ok(Paid {
            stamp: pin.turn_stamp(tx)?,
            idle: turn.idle,
            seen: row.last_seen_at,
            delivered: row.last_delivered_at,
        })
    })
    .unwrap()
}

fn config(pair: &Pair<'_>) {
    // Same literal nodeTest executable as the live positive control in native::tools.
    let path = pair.roots[0].path.join("squeal.config.json");
    let Value::Object(mut cfg) = squeal_json::parse(&fs::read_to_string(&path).unwrap()).unwrap()
    else {
        unreachable!()
    };
    let project = object! {
        "name"=>"app", "node"=>pair.roots[0].node.to_str().unwrap(),
        "include"=>array!["**/*.test.mjs"]
    };
    cfg.insert("nodeTest", array![project]);
    cfg.insert("testCommand", object! {"denyWhenCurrent"=>true});
    fs::write(path, to_string(&cfg.into())).unwrap();
}

fn regression(linked: bool, test: fn(&Pair<'_>, &Pin, &str)) {
    fixture::with_clone(|pair| {
        config(pair);
        let d = empty_start(pair);
        check(
            pair,
            "session-start",
            start(pair, "resume"),
            &context("SessionStart", HEADER),
        );
        let pin = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            pair.key(0, "session", "main").resolve(tx)
        })
        .unwrap()
        .unwrap();
        assert!(paid(pair, &pin, 0).idle.is_some());
        pair.roots[0].edit("broken", "before-loss");
        pair.produced(&d, 0, 1, 1);
        without_engine(pair, d, linked, |pair| {
            writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                let expected = pair.key(usize::from(linked), "session", "main");
                let owner: String = tx.query_row(
                    "SELECT updated_by FROM test_files WHERE project='app' AND path='x.test.mjs'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(owner, expected.identity().worktree_id);
                Ok(())
            })
            .unwrap();
            // The input now passes on disk. Neither owner can assert that from SQL.
            pair.roots[0].edit("good", "unobserved");
            test(pair, &pin, &failure(linked));
        });
    });
}

fn told(pair: &Pair<'_>, pin: &Pin, outcome: Outcome) {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let id = tx.query_row(
            "SELECT check_id FROM known_states WHERE worktree_id=? AND outcome='fail'
             AND validity='current' AND observed_at=1",
            [&pin.key().identity().worktree_id],
            |r| r.get(0),
        )?;
        assert_eq!(pin.view(tx)?.told(id).unwrap().outcome, outcome);
        Ok(())
    })
    .unwrap();
}

fn prompt(pair: &Pair<'_>, pin: &Pin, failure: &str) {
    let before = paid(pair, pin, 0);
    let command = format!("{} --test x.test.mjs", pair.roots[0].node.display());
    check(
        pair,
        "pre-tool-use",
        object! {
            "session_id"=>"session", "hook_event_name"=>"PreToolUse", "cwd"=>pair.roots[0].name(),
            "tool_name"=>"Bash", "tool_input"=>object!{"command"=>command}
        },
        "",
    );
    let resumed = paid(pair, pin, 0);
    assert!(resumed.idle.is_none() && resumed.stamp != before.stamp);
    check(pair, "interrupt", input(pair, "Interrupt"), "");
    let ended = paid(pair, pin, 0);
    let idle = ended.idle.as_ref().expect("Interrupt must end the turn");
    assert_eq!(idle.handoff_at, None);
    assert_eq!(idle.revision, Some(1));
    let key: String = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        tx.query_row(
            "SELECT key FROM test_file_keys WHERE worktree_id=? AND project='app' AND path='x.test.mjs'",
            [&pin.key().identity().worktree_id],
            |r| r.get(0),
        )
    }).unwrap();
    assert_eq!(idle.files, ["app\0x.test.mjs"]);
    assert_eq!(
        idle.keys,
        Some(vec![("app\0x.test.mjs".into(), Some(key.into()))])
    );
    let payload = input(pair, "UserPromptSubmit");
    lost_live(pair, 0, Codex, "user-prompt-submit", payload.clone());
    let lost = paid(pair, pin, 0);
    // ResetPrompt commits first. A broken stdout must not pay the offered delta.
    assert!(lost.stamp != ended.stamp && lost.idle == ended.idle);
    assert_eq!((lost.seen, lost.delivered), (ended.seen, None));
    told(pair, pin, Outcome::Pass);
    check(
        pair,
        "user-prompt-submit",
        payload.clone(),
        &context("UserPromptSubmit", failure),
    );
    let heard = paid(pair, pin, 1);
    assert!(heard.stamp != lost.stamp && heard.idle.is_none());
    assert_eq!(heard.delivered, Some(heard.seen));
    told(pair, pin, Outcome::Fail);
    check(pair, "user-prompt-submit", payload, "");
    let next = paid(pair, pin, 1);
    assert!(next.stamp != heard.stamp);
    assert_eq!(next.delivered, heard.delivered);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn private_prompt() {
    regression(false, prompt);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn peer_prompt() {
    regression(true, prompt);
}

fn edit(pair: &Pair<'_>, pin: &Pin, failure: &str) {
    let payload = object! {
        "session_id"=>"session", "hook_event_name"=>"PreToolUse", "cwd"=>pair.roots[0].name(),
        "tool_name"=>"apply_patch", "tool_input"=>object!{}
    };
    let before = paid(pair, pin, 0);
    lost_live(pair, 0, Codex, "pre-tool-use", payload.clone());
    let lost = paid(pair, pin, 0);
    assert!(lost.stamp == before.stamp && lost.idle == before.idle);
    assert_eq!((lost.seen, lost.delivered), (before.seen, None));
    told(pair, pin, Outcome::Pass);
    let reason = format!(
        "{failure}\n\nSqueal policy interrupt.onRegression denied this apply_patch call, so the edit was not applied. The same call can be re-issued; this regression does not deny again."
    );
    let deny = object! {"hookSpecificOutput"=>object! {
        "hookEventName"=>"PreToolUse", "permissionDecision"=>"deny", "permissionDecisionReason"=>reason
    }};
    check(pair, "pre-tool-use", payload.clone(), &to_string(&deny));
    let heard = paid(pair, pin, 1);
    assert!(heard.stamp != lost.stamp && heard.idle.is_none());
    assert_eq!(heard.delivered, Some(heard.seen));
    told(pair, pin, Outcome::Fail);
    for _ in 0..2 {
        check(pair, "pre-tool-use", payload.clone(), "");
        let next = paid(pair, pin, 1);
        assert!(next.seen > heard.seen && next.stamp == heard.stamp);
        assert_eq!(next.delivered, heard.delivered);
    }
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn private_edit() {
    regression(false, edit);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn peer_edit() {
    regression(true, edit);
}
