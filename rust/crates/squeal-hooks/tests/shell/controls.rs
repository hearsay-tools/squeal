use super::*;
use squeal_hooks::Harness::*;

fn options(h: Harness) -> Options {
    Options::new(h, "squeal".into(), |key| {
        assert!(h == ClaudeCode || key == "SQUEAL_HOOK_DEBUG");
        match key {
            "CLAUDE_CODE_SESSION_ATTENDED" => Some("1"),
            "SQUEAL_WAITER_TIMEOUT_MS" => Some(" \u{FEFF}0x7d "),
            _ => None,
        }
    })
}

#[test]
fn pre_tool_deadline_charges_decision_not_output() {
    let stdin = concat!(
        r#"{"conversationId":"s","#,
        r#""hookEventName":"PreToolUse","#,
        r#""cwd":"/repo","#,
        r#""toolCall":{"name":"write_file"}}"#,
    );
    for elapsed in [1499, 1500, 1501] {
        let mut f = Fixture {
            elapsed,
            held: true,
            reply: Some("denied".into()),
            ..Fixture::default()
        };
        assert_eq!(run("pre-tool-use", stdin, &options(Antigravity), &mut f), 0);
        if elapsed < 1500 {
            assert_eq!(f.stdout, br#"{"decision":"deny","reason":"denied"}"#);
            assert_eq!(
                f.receipt,
                ["prepare", "stdout", "ok", "commit", "close", "sent"]
            );
        } else {
            assert!(f.stdout.is_empty());
            assert_eq!(f.receipt, ["prepare", "abandon", "close", "sent"]);
        }
    }
}

#[test]
fn invalid_keys_cannot_overwrite_another_session_root() {
    for id in ["main", "child\\u0000x", "child\\nother", &"x".repeat(1025)] {
        let mut f = Fixture::default();
        let stdin = format!(
            concat!(
                r#"{{"session_id":"s","#,
                r#""agent_id":"{id}","#,
                r#""hook_event_name":"SubagentStart","#,
                r#""cwd":"/repo"}}"#,
            ),
            id = id
        );
        assert_eq!(run("subagent-start", &stdin, &options(Codex), &mut f), 0);
        assert!(f.calls.is_empty());
        assert!(f.roots.is_empty());
    }
}

#[test]
fn child_retains_own_root_until_nonblocking_stop_then_falls_back_to_parent() {
    let options = options(Codex);
    let mut f = Fixture::default();
    let mut step = |name, cwd, agent, reply| {
        f.reply = Some(reply);
        let stdin = object! {
            "session_id" => "s",
            "agent_id" => agent,
            "cwd" => cwd,
            "hook_event_name" => "event"
        };
        run(name, &squeal_json::to_string(&stdin), &options, &mut f);
    };
    step("session-start", "/repo", "", Value::Null);
    step("subagent-start", "/other", "child", Value::Null);
    step("subagent-stop", "/repo", "child", object! {"block"=>"hold"});
    step("subagent-stop", "/repo", "child", Value::Null);
    step("post-tool-use", "/other", "child", Value::Null);
    let roots: Vec<_> = f
        .calls
        .iter()
        .filter(|v| v["op"] == "stopTurn" || v["op"] == "open")
        .map(|v| v["root"].as_str().unwrap())
        .collect();
    assert_eq!(roots, ["/other", "/other", "/repo"]);
}

#[test]
fn waiter_uses_js_number_and_writes_raw_utf8_not_json() {
    let mut f = Fixture {
        reply: Some(JsString::from_utf16(vec![0xd800]).into()),
        ..Fixture::default()
    };
    let stdin = concat!(
        r#"{"session_id":"s","#,
        r#""hook_event_name":"Stop","#,
        r#""cwd":"/repo"}"#,
    );
    assert_eq!(run("waiter", stdin, &options(ClaudeCode), &mut f), 2);
    assert_eq!(f.stderr, "�".as_bytes());
    assert_eq!(f.calls.last().unwrap()["timeoutMs"], 125_i64);
}

#[test]
fn claude_end_deduplicates_distinct_locations_of_the_same_clone() {
    let mut options = options(ClaudeCode);
    options.project_dir = Some("/repo".into());
    let mut f = Fixture::default();
    f.roots.insert(
        "s".into(),
        Location {
            root: "/linked".into(),
            common_dir: "/repo/.git".into(),
        },
    );
    let stdin = concat!(
        r#"{"session_id":"s","#,
        r#""hook_event_name":"SessionEnd","#,
        r#""cwd":"/other"}"#,
    );
    assert_eq!(run("session-end", stdin, &options, &mut f), 0);
    assert_eq!(
        f.calls.last().unwrap()["roots"],
        squeal_json::array!["/linked"]
    );
    assert!(f.roots.is_empty());
}

#[test]
fn only_registration_context_names_the_skill_and_preserves_surrogates() {
    let mut options = options(Codex);
    options.skill = Some("/kept".into());
    let stdin = concat!(
        r#"{"session_id":"s","#,
        r#""hook_event_name":"PostToolUse","#,
        r#""cwd":"/repo"}"#,
    );
    let primer = "Squeal runs this repository's checks.";
    for (reply, kept) in [
        (primer.to_owned(), false),
        (format!("header\n\n{primer}"), true),
        (format!("header\n\n{primer}\nnext"), false),
        (format!("header\n\n{primer}{}", "x".repeat(1500)), false),
    ] {
        let mut f = Fixture {
            reply: Some(reply.into()),
            ..Fixture::default()
        };
        assert_eq!(run("post-tool-use", stdin, &options, &mut f), 0);
        assert_eq!(String::from_utf8(f.stdout).unwrap().contains("/kept"), kept);
    }
    let mut f = Fixture {
        reply: Some(JsString::from_utf16(vec![0xd800]).into()),
        ..Fixture::default()
    };
    assert_eq!(run("post-tool-use", stdin, &options, &mut f), 0);
    assert_eq!(
        f.stdout,
        br#"{"hookSpecificOutput":{"hookEventName":"PostToolUse","additionalContext":"\ud800"}}"#
    );
}
