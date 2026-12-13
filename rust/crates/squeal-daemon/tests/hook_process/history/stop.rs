//! 032-232: private registered Fast after the clone service exits.
//! TS 0.1.811 shared/stop.ts and codex/handlers.ts: quiet ends the turn,
//! news keeps it, and only policy can continue a real child.
use super::*;

// Enter a real turn without spending the failure. A silent refusal while
// already idle must not pass for an End.
fn enter(pair: &Pair<'_>, pin: &Pin) -> Paid {
    check(
        pair,
        "pre-tool-use",
        object! {
            "session_id"=>"session", "hook_event_name"=>"PreToolUse", "cwd"=>pair.roots[0].name(),
            "tool_name"=>"Bash", "tool_input"=>object!{"command"=>"pwd"}
        },
        "",
    );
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
        check(
            pair,
            "user-prompt-submit",
            prompt.clone(),
            &context("UserPromptSubmit", failure),
        );
        let heard = paid(pair, pin, 1);
        assert!(heard.stamp != ended.stamp && heard.idle.is_none());
        assert_eq!(heard.delivered, Some(heard.seen));
        told(pair, pin, Outcome::Fail);
        check(pair, "user-prompt-submit", prompt, "");
        assert_eq!(paid(pair, pin, 1).delivered, heard.delivered);
    });
}
