//! 032-900 through the real entries: a SubagentStop takes another way into the
//! daemon than the other events, with its leave already marked.
use super::*;

fn event(pair: &Pair<'_>, agent: &str, name: &str) -> squeal_json::Object {
    let event = object! {"cwd"=>pair.roots[0].name(), "hook_event_name"=>name, "agent_id"=>agent,
    "session_id"=>"session", "agent_type"=>"worker", "stop_hook_active"=>false};
    let Value::Object(o) = event else {
        unreachable!()
    };
    o
}

fn call(pair: &Pair<'_>, h: Harness, agent: &str, tool: &str, change: impl FnOnce()) -> String {
    let input = object! {"command"=>"true", "file_path"=>"helper.mjs"};
    let mut before = event(pair, agent, "PreToolUse");
    before.insert("tool_name", tool);
    before.insert("tool_input", input);
    let out = stdout(pair.native(0, h, "pre-tool-use", before.into(), Capture));
    change();
    out + &after(pair, h, agent, tool)
}

fn after(pair: &Pair<'_>, h: Harness, agent: &str, tool: &str) -> String {
    let input = object! {"command"=>"true", "file_path"=>"helper.mjs"};
    let (entry, name) = match h {
        Codex => ("post-tool-use", "PostToolUse"),
        _ => ("post-tool-batch", "PostToolBatch"),
    };
    let mut after = event(pair, agent, name);
    after.insert("tool_name", tool);
    after.insert("tool_input", input.clone());
    after.insert(
        "tool_calls",
        array![object! {"tool_name"=>tool,"tool_input"=>input,"tool_response"=>object!{},"tool_use_id"=>"1"}],
    );
    stdout(pair.native(0, h, entry, after.into(), Capture))
}

/// The first calls of a subagent, four at once: each hook takes up its turn.
fn at_once(pair: &Pair<'_>, h: Harness, agent: &str) {
    let calls = ["Bash", "Read", "Bash", "Read"].map(|tool| {
        let mut before = event(pair, agent, "PreToolUse");
        before.insert("tool_name", tool);
        before.insert("tool_input", object! {"command"=>"true"});
        pair.native(0, h, "pre-tool-use", before.into(), Capture)
    });
    for call in calls {
        assert_eq!(stdout(call), "");
    }
    // The hook after one of them speaks for all in Claude Code.
    for _ in 0..if h == Codex { 4 } else { 1 } {
        assert_eq!(after(pair, h, agent, "Bash"), "");
    }
}

fn stops(pair: &Pair<'_>, h: Harness, agent: &str) -> String {
    let entry = if h == Codex { "subagent-stop" } else { "stop" };
    let stop = event(pair, agent, "SubagentStop").into();
    stdout(pair.native(0, h, entry, stop, Capture))
}

fn is_there(pair: &Pair<'_>, agent: &str) -> bool {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        Ok(pair.key(0, "session", agent).resolve(tx)?.is_some())
    })
    .unwrap()
}

fn readers(h: Harness, edit: &str) {
    fixture::with_clone(|pair| {
        let config = pair.roots[0].path.join("squeal.config.json");
        let orig = fs::read_to_string(&config).unwrap();
        let policy = r#"{"stop":{"blockOnKnownFailures":true},"#;
        fs::write(config, orig.replacen('{', policy, 1)).unwrap();
        let d = empty_start(pair);
        register(pair, h);
        for agent in ["reads", "edits", "shell", "one", "two", "three"] {
            let entry = if h == Codex {
                "subagent-start"
            } else {
                "session-start"
            };
            let start = event(pair, agent, "SubagentStart").into();
            assert!(stdout(pair.native(0, h, entry, start, Capture)).contains("SQUEAL"));
        }
        let broken = || {
            pair.roots[0].edit("broken", "by a command");
            pair.produced(&d, 0, 1, 1);
        };
        let told = call(pair, h, "shell", "Bash", broken);
        let told = told + &call(pair, h, "shell", "Read", || ());
        assert!(told.contains("FAIL"), "{told}");
        // The change is another's, and older than what the reader does.
        std::thread::sleep(std::time::Duration::from_millis(2100));
        for tool in ["Read", "Bash", "Bash"] {
            assert_eq!(call(pair, h, "reads", tool, || ()), "");
        }
        assert_eq!(stops(pair, h, "reads"), "");
        assert!(!is_there(pair, "reads"));
        for agent in ["one", "two", "three"] {
            at_once(pair, h, agent);
            assert_eq!(stops(pair, h, agent), "");
        }
        let told = call(pair, h, "edits", edit, || ());
        assert!(told.contains("FAIL"), "{told}");
        for agent in ["edits", "shell"] {
            assert!(stops(pair, h, agent).contains(r#""decision":"block""#));
            assert!(is_there(pair, agent));
        }
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn only_a_subagent_that_changed_something_hears_and_is_held() {
    readers(ClaudeCode, "Edit");
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn the_same_holds_in_codex() {
    readers(Codex, "apply_patch");
}
