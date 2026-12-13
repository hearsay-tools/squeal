//! 032-232: private registered Fast after the clone service exits.
//! TS 0.1.811 shared/stop.ts and codex/handlers.ts: quiet ends the turn,
//! news keeps it, and only policy can continue a real child.
use super::*;

fn epoch(pair: &Pair<'_>, pin: &Pin) -> u64 {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let stamp = consumers::preflight(tx, pin.key(), Some(pin), Codex)?.unwrap();
        assert!(&stamp.generation == pin.generation());
        Ok(stamp.turn)
    })
    .unwrap()
}

// Enter a real turn without spending the failure. A silent refusal while
// already idle must not pass for an End.
fn enter(pair: &Pair<'_>, pin: &Pin) -> Paid {
    let read = object! {
        "session_id"=>"session", "hook_event_name"=>"PreToolUse", "cwd"=>pair.roots[0].name(),
        "tool_name"=>"Bash", "tool_input"=>object!{"command"=>"pwd"}
    };
    check(pair, "pre-tool-use", read, "");
    assert_eq!(epoch(pair, pin), 1);
    let state = paid(pair, pin, 0);
    assert!(state.idle.is_none() && state.delivered.is_none());
    told(pair, pin, Outcome::Pass);
    state
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn quiet_keeps_unheard_failure() {
    regression(false, |pair, pin, failure| {
        let before = enter(pair, pin);
        let quiet = object! {
            "session_id"=>"session", "hook_event_name"=>"Stop", "cwd"=>pair.roots[0].name(),
            "stop_hook_active"=>true
        };
        check(pair, "stop", quiet, "");
        let ended = paid(pair, pin, 0);
        assert!(ended.stamp == before.stamp && ended.delivered.is_none());
        let key: String = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            tx.query_row(
                "SELECT key FROM test_file_keys WHERE worktree_id=? AND project='app' AND path='x.test.mjs'",
                [&pin.key().identity().worktree_id],
                |r| r.get(0),
            )
        }).unwrap();
        let idle = ended.idle.unwrap();
        assert_eq!(idle.revision, Some(1));
        assert!(!idle.new_files && idle.handoff_at.is_none());
        assert_eq!(idle.files, ["app\0x.test.mjs"]);
        assert_eq!(
            idle.keys,
            Some(vec![("app\0x.test.mjs".into(), Some(key.into()))])
        );
        told(pair, pin, Outcome::Pass);
        let prompt = input(pair, "UserPromptSubmit");
        let report = context("UserPromptSubmit", failure);
        check(pair, "user-prompt-submit", prompt.clone(), &report);
        // ResetPrompt rotates once, then the accepted idle-to-active delta once more.
        assert_eq!(epoch(pair, pin), 3);
        let heard = paid(pair, pin, 1);
        assert!(heard.stamp != ended.stamp && heard.idle.is_none());
        assert_eq!(heard.delivered, Some(heard.seen));
        told(pair, pin, Outcome::Fail);
        check(pair, "user-prompt-submit", prompt, "");
        assert_eq!(epoch(pair, pin), 4);
        assert_eq!(paid(pair, pin, 1).delivered, heard.delivered);
    });
}

// 130's private file only. Create exclusively after shutdown.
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

// TS stop.newsText appends a current-file count at retained validity. On
// unobserved disk edits only the recorded key matches (032-152, 032-210).
const NEWS: &str = "SQUEAL · 1 check changed (1 test) at revision 1
Revision 1 (changed helper.mjs): The daemon is stopped until `squeal start` (`squeal stop --until-start`); no edit or Git operation starts one; results are as of revision 1. No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 1, stale
      fixed diagnostic
      at x.test.mjs:26:33
      its imports include files changed here since this session started: helper.mjs

Full output: squeal why '[app] x.test.mjs > linked'
Recorded at revision 1; workspace not verified.
Recorded failures: 1 failure (matched): [app] x.test.mjs > linked (failed at revision 1).
Checks (excluding setup): 2 matched, 0 pending, 0 stale, 0 unknown. File-level subset: 1 matched, 0 pending, 0 stale, 0 unknown. Listed test files: 1 matched, 0 pending, 0 stale, 0 unknown. `squeal status` shows details.";

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn stopped_main_rejects_lost_output_then_pays_once() {
    regression(false, |pair, pin, _| {
        let before = enter(pair, pin);
        stopped(pair, pin, || {
            let stop = input(pair, "Stop");
            lost_live(pair, 0, Codex, "stop", stop.clone());
            let lost = paid(pair, pin, 0);
            assert!(lost.stamp == before.stamp && lost.idle.is_none());
            assert_eq!((lost.seen, lost.delivered), (before.seen, None));
            told(pair, pin, Outcome::Pass);
            let block = to_string(&object! {"decision"=>"block", "reason"=>NEWS});
            check(pair, "stop", stop.clone(), &block);
            let heard = paid(pair, pin, 1);
            assert!(heard.stamp == before.stamp && heard.idle.is_none());
            assert_eq!(heard.delivered, Some(heard.seen));
            told(pair, pin, Outcome::Fail);
            for _ in 0..2 {
                check(pair, "stop", stop.clone(), "");
                let next = paid(pair, pin, 1);
                assert!(next.stamp == heard.stamp);
                assert_eq!(next.delivered, heard.delivered);
                let idle = next.idle.unwrap();
                assert_eq!(idle.revision, Some(1));
                assert!(idle.files.is_empty() && idle.handoff_at.is_none());
            }
        });
    });
}

fn resolve(pair: &Pair<'_>, agent: &str) -> Pin {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        pair.key(0, "session", agent).resolve(tx)
    })
    .unwrap()
    .unwrap()
}

fn parent_start(pair: &Pair<'_>) -> Pin {
    let header = context("SessionStart", HEADER);
    check(pair, "session-start", start(pair, "resume"), &header);
    resolve(pair, "main")
}

fn route(pair: &Pair<'_>, host: Harness, pin: &Pin, kept: bool) {
    use squeal_daemon::session_roots::SessionRoots;
    use squeal_hooks::shell::Roots;
    let root = &pair.roots[0].path;
    let dir = root.with_file_name("sessions");
    let mut routes = SessionRoots::new(&dir, root, host, &[(root, pair.scratch)]).unwrap();
    let id = pin.key().identity();
    let key = format!("{}\0{}", id.session_id, id.agent_id);
    let saved = routes.get(&key.into()).map(|r| r.root);
    assert!(routes.take_error().is_none());
    assert_eq!(saved.as_deref(), kept.then_some(pair.roots[0].name()));
}

fn gone(pair: &Pair<'_>, pin: &Pin, main: &Pin, parent: &Paid) {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        assert!(pin.key().resolve(tx)?.is_none() && pin.key().registration(tx)?.is_none());
        // A paid parent retains its consumer but neither registration seed.
        let counts: (i64, i64) = tx.query_row(
            "SELECT (SELECT count(*) FROM consumers), count(*) FROM meta
             WHERE key LIKE 'dev.hook-seed:%' OR key LIKE 'dev.lifecycle-lines:%'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        assert_eq!(counts, (1, 0));
        Ok(())
    })
    .unwrap();
    let after = paid(pair, main, 0);
    assert!(after.stamp == parent.stamp && after.idle == parent.idle);
    assert_eq!((after.seen, after.delivered), (parent.seen, None));
}

fn child_stop(pair: &Pair<'_>, active: bool) -> Value {
    object! {
        "session_id"=>"session", "hook_event_name"=>"SubagentStop", "cwd"=>pair.roots[0].name(),
        "agent_id"=>"child", "stop_hook_active"=>active
    }
}

fn block_child(pair: &Pair<'_>, pin: &Pin, before: &Paid) {
    let leaving =
        || writer::snapshot(pair.scratch, StoreKind::Main, |tx| pin.leave_stamp(tx)).unwrap();
    assert_eq!(epoch(pair, pin), 0);
    assert!(leaving().is_none());
    let stop = child_stop(pair, false);
    lost_live(pair, 0, Codex, "subagent-stop", stop.clone());
    route(pair, Codex, pin, true);
    let lost = paid(pair, pin, 0);
    assert!(leaving().is_some() && lost.stamp == before.stamp && lost.idle == before.idle);
    assert_eq!((lost.seen, lost.delivered), (before.seen, None));
    told(pair, pin, Outcome::Pass);
    let reason = format!(
        "Squeal policy stop.blockOnKnownFailures is on. Against the recorded keys at revision 1: 1 failure (matched): [app] x.test.mjs > linked (failed at revision 1).\n\n{NEWS}"
    );
    let block = to_string(&object! {"decision"=>"block", "reason"=>reason});
    check(pair, "subagent-stop", stop, &block);
    let heard = paid(pair, pin, 1);
    route(pair, Codex, pin, true);
    assert_eq!(epoch(pair, pin), 1);
    assert!(leaving().is_none() && heard.idle.is_none() && heard.stamp != before.stamp);
    assert_eq!(heard.delivered, Some(heard.seen));
    told(pair, pin, Outcome::Fail);
}

fn real_child(block: bool) {
    fixture::with_clone(|pair| {
        if block {
            let path = pair.roots[0].path.join("squeal.config.json");
            let config = fs::read_to_string(&path).unwrap();
            let policy = r#"{"stop":{"blockOnKnownFailures":true},"#;
            fs::write(path, config.replacen('{', policy, 1)).unwrap();
        }
        let d = empty_start(pair);
        let main = parent_start(pair);
        let start = object! {
            "session_id"=>"session", "hook_event_name"=>"SubagentStart",
            "agent_id"=>"child", "cwd"=>pair.roots[0].name()
        };
        let out = pair
            .native(0, Codex, "subagent-start", start, Capture)
            .finish();
        assert_eq!((out.code, out.err), (0, String::new()));
        let text = squeal_json::parse(&out.out.unwrap()).unwrap();
        assert_eq!(text["hookSpecificOutput"]["hookEventName"], "SubagentStart");
        let pin = resolve(pair, "child");
        assert!(pin.generation() != main.generation());
        pair.roots[0].edit("broken", "before-loss");
        pair.produced(&d, 0, 1, 1);
        without_engine(pair, d, false, |pair| {
            pair.roots[0].edit("good", "unobserved");
            let parent = paid(pair, &main, 0);
            route(pair, Codex, &pin, true);
            let before = paid(pair, &pin, 0);
            assert!(before.idle.is_some() && before.delivered.is_none());
            told(pair, &pin, Outcome::Pass);
            stopped(pair, &pin, || {
                if block {
                    block_child(pair, &pin, &before);
                }
                // News alone is suppressed by Codex, but still needs a
                // successful silent vote for the marked child to depart.
                for _ in 0..2 {
                    check(pair, "subagent-stop", child_stop(pair, block), "");
                    route(pair, Codex, &pin, false);
                    gone(pair, &pin, &main, &parent);
                    told(pair, &main, Outcome::Pass);
                }
            });
        });
    });
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn stopped_child_suppressed_news_departs() {
    real_child(false);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn stopped_child_lost_then_blocked_then_active() {
    real_child(true);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn claude_fork_removes_stale_registration_without_ensure() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let main = parent_start(pair);
        let event = |name: &str, kind: &str| {
            object! {
                "session_id"=>"fork-session", "hook_event_name"=>name, "cwd"=>pair.roots[0].name(),
                "agent_id"=>"child", "agent_type"=>kind
            }
        };
        let start = event("SubagentStart", "worker");
        let stop = event("SubagentStop", "");
        // A fork cannot register. Seed the old consumer via a real Start.
        lost_live(pair, 0, ClaudeCode, "session-start", start);
        let key = pair.key(0, "fork-session", "child");
        let pin = debt(pair, &key, ClaudeCode, true, true);
        without_engine(pair, d, false, |pair| {
            let parent = paid(pair, &main, 0);
            route(pair, ClaudeCode, &pin, true);
            for _ in 0..2 {
                let out = pair
                    .native(0, ClaudeCode, "stop", stop.clone(), Capture)
                    .finish();
                assert_eq!(out.code, 0);
                assert_eq!(out.err, "");
                assert_eq!(out.out.unwrap(), "");
                route(pair, ClaudeCode, &pin, false);
                gone(pair, &pin, &main, &parent);
            }
        });
    });
}
