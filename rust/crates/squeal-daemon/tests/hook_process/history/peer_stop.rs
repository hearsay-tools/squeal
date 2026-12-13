//! 032-244: registered Stop on a Ready clone with only a linked engine.
use super::*;

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn quiet_ends_without_paying() {
    regression(true, |pair, pin, failure| {
        let before = enter(pair, pin);
        let quiet = object! {
            "session_id"=>"session", "hook_event_name"=>"Stop", "cwd"=>pair.roots[0].name(),
            "stop_hook_active"=>true
        };
        check(pair, "stop", quiet, "");
        let ended = paid(pair, pin, 0);
        assert!(ended.stamp == before.stamp && ended.delivered.is_none());
        let idle = ended.idle.unwrap();
        assert_eq!(idle.revision, Some(1));
        assert!(!idle.new_files && idle.handoff_at.is_none());
        assert_eq!(idle.files, ["app\0x.test.mjs"]);
        told(pair, pin, Outcome::Pass);
        let prompt = input(pair, "UserPromptSubmit");
        check(
            pair,
            "user-prompt-submit",
            prompt,
            &context("UserPromptSubmit", failure),
        );
        told(pair, pin, Outcome::Fail);
    });
}

fn enter(pair: &Pair<'_>, pin: &Pin) -> Paid {
    let read = object! {
        "session_id"=>"session", "hook_event_name"=>"PreToolUse", "cwd"=>pair.roots[0].name(),
        "tool_name"=>"Bash", "tool_input"=>object!{"command"=>"pwd"}
    };
    check(pair, "pre-tool-use", read, "");
    let state = paid(pair, pin, 0);
    assert_eq!(stamp(pair, pin).turn, 1);
    assert!(state.idle.is_none() && state.delivered.is_none());
    told(pair, pin, Outcome::Pass);
    state
}

fn stamp(pair: &Pair<'_>, pin: &Pin) -> squeal_daemon::socket::native::Stamp {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let stamp = consumers::preflight(tx, pin.key(), Some(pin), Codex)?.unwrap();
        assert!(&stamp.generation == pin.generation());
        Ok(stamp)
    })
    .unwrap()
}

// 130's until-start marker belongs to this worktree only, not the live peer.
fn stopped(pair: &Pair<'_>, pin: &Pin, run: impl FnOnce()) {
    use squeal_keys::digest::sha256_hex;
    use std::{io::Write, os::unix::fs::MetadataExt};
    const MARK: &str = r#"{"at":1,"untilStart":true,"tree":null}"#;
    let digest = sha256_hex(&[
        pair.scratch.clone_id().as_bytes(),
        b"\0",
        pin.key().identity().worktree_id.as_bytes(),
    ]);
    let socket = pair.scratch.socket().unwrap();
    let mut file = tempfile::Builder::new()
        .prefix(&format!("stop-{digest}.json"))
        .rand_bytes(0)
        .tempfile_in(socket.parent().unwrap())
        .unwrap();
    file.write_all(MARK.as_bytes()).unwrap();
    run();
    file.as_file().try_lock().unwrap();
    assert_eq!(
        file.as_file().metadata().unwrap().ino(),
        fs::symlink_metadata(file.path()).unwrap().ino()
    );
    assert_eq!(fs::read_to_string(file.path()).unwrap(), MARK);
    file.close().unwrap();
}

// TS 0.1.811 shared/stop.ts can describe retained validity as current. As
// in 232, require the recorded match only. Unlike 232 the latest closure
// belongs to a different key on the peer: no helper import attribution.
fn news(presence: &str) -> String {
    format!("SQUEAL · 1 check changed (1 test) at revision 1
Revision 1 (changed helper.mjs): {presence} No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 1, stale
      fixed diagnostic
      at x.test.mjs:26:33

Full output: squeal why '[app] x.test.mjs > linked'
Recorded at revision 1; workspace not verified.
Recorded failures: 1 failure (matched): [app] x.test.mjs > linked (failed at revision 1).
Checks (excluding setup): 2 matched, 0 pending, 0 stale, 0 unknown. File-level subset: 1 matched, 0 pending, 0 stale, 0 unknown. Listed test files: 1 matched, 0 pending, 0 stale, 0 unknown. `squeal status` shows details.")
}

const STOPPED: &str = "The daemon is stopped until `squeal start` (`squeal stop --until-start`); no edit or Git operation starts one; results are as of revision 1.";

fn block(reason: &str) -> String {
    to_string(&object! {"decision"=>"block", "reason"=>reason})
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn stopped_rejects_lost_output_then_pays_once() {
    regression(true, |pair, pin, _| {
        let before = enter(pair, pin);
        stopped(pair, pin, || {
            let stop = input(pair, "Stop");
            lost_live(pair, 0, Codex, "stop", stop.clone());
            let lost = paid(pair, pin, 0);
            assert!(lost.stamp == before.stamp && lost.idle.is_none());
            assert_eq!((lost.seen, lost.delivered), (before.seen, None));
            told(pair, pin, Outcome::Pass);
            check(pair, "stop", stop.clone(), &block(&news(STOPPED)));
            let heard = paid(pair, pin, 1);
            assert!(heard.stamp == before.stamp && heard.idle.is_none());
            assert_eq!(heard.delivered, Some(heard.seen));
            told(pair, pin, Outcome::Fail);
            check(pair, "stop", stop, "");
            let end = paid(pair, pin, 1);
            assert!(end.stamp == before.stamp && end.delivered == heard.delivered);
            let idle = end.idle.unwrap();
            assert!(idle.files.is_empty() && idle.handoff_at.is_none());
            assert_eq!(idle.revision, Some(1));
        });
    });
}

fn policy(pair: &Pair<'_>, prefix: &str) {
    let path = pair.roots[0].path.join("squeal.config.json");
    let config = fs::read_to_string(&path).unwrap();
    fs::write(path, config.replacen('{', prefix, 1)).unwrap();
}

fn resolve(pair: &Pair<'_>, agent: &str) -> Pin {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        pair.key(0, "session", agent).resolve(tx)
    })
    .unwrap()
    .unwrap()
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn child_leave_survives_loss_until_policy_block_then_departs() {
    fixture::with_clone(|pair| {
        policy(pair, r#"{"stop":{"blockOnKnownFailures":true},"#);
        let d = empty_start(pair);
        check(
            pair,
            "session-start",
            start(pair, "resume"),
            &context("SessionStart", HEADER),
        );
        let main = resolve(pair, "main");
        let child = |name: &str, active: bool| object! {"session_id"=>"session","hook_event_name"=>name,"agent_id"=>"child","cwd"=>pair.roots[0].name(),"stop_hook_active"=>active};
        let start = child("SubagentStart", false);
        let stop = child("SubagentStop", false);
        let last = child("SubagentStop", true);
        let out = pair
            .native(0, Codex, "subagent-start", start, Capture)
            .finish();
        assert_eq!((out.code, out.err), (0, String::new()));
        assert_eq!(
            squeal_json::parse(&out.out.unwrap()).unwrap()["hookSpecificOutput"]["hookEventName"],
            "SubagentStart"
        );
        let pin = resolve(pair, "child");
        assert!(pin.generation() != main.generation());
        pair.roots[0].edit("broken", "before-loss");
        pair.produced(&d, 0, 1, 1);
        without_engine(pair, d, true, |pair| {
            stopped(pair, &pin, || {
                pair.roots[0].edit("good", "unobserved");
                let parent = paid(pair, &main, 0);
                let before = paid(pair, &pin, 0);
                let leaving = || {
                    writer::snapshot(pair.scratch, StoreKind::Main, |tx| pin.leave_stamp(tx))
                        .unwrap()
                };
                assert!(leaving().is_none() && before.idle.is_some());
                assert_eq!(stamp(pair, &pin).turn, 0);
                lost_live(pair, 0, Codex, "subagent-stop", stop.clone());
                let lost = paid(pair, &pin, 0);
                assert!(
                    leaving().is_some() && lost.stamp == before.stamp && lost.idle == before.idle
                );
                assert_eq!((lost.seen, lost.delivered), (before.seen, None));
                told(pair, &pin, Outcome::Pass);
                let reason = format!(
                    "Squeal policy stop.blockOnKnownFailures is on. Against the recorded keys at revision 1: 1 failure (matched): [app] x.test.mjs > linked (failed at revision 1).\n\n{}",
                    news(STOPPED)
                );
                check(pair, "subagent-stop", stop, &block(&reason));
                let heard = paid(pair, &pin, 1);
                assert!(leaving().is_none() && heard.idle.is_none());
                assert_eq!(stamp(pair, &pin).turn, 1);
                assert_eq!(heard.delivered, Some(heard.seen));
                told(pair, &pin, Outcome::Fail);
                check(pair, "subagent-stop", last, "");
                writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                    assert!(
                        pin.key().resolve(tx)?.is_none() && pin.key().registration(tx)?.is_none()
                    );
                    Ok(())
                })
                .unwrap();
                let after = paid(pair, &main, 0);
                assert!(after.stamp == parent.stamp && after.idle == parent.idle);
                assert_eq!((after.seen, after.delivered), (parent.seen, None));
                told(pair, &main, Outcome::Pass);
            })
        });
    });
}
