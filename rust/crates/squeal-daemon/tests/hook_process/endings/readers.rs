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
    // Only Claude Code names a command that it leaves running.
    let input = object! {"command"=>"true", "file_path"=>"helper.mjs",
    "run_in_background"=>agent == "later" && h == ClaudeCode};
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

fn starts(pair: &Pair<'_>, h: Harness, agent: &str) {
    let entry = match h {
        Codex => "subagent-start",
        _ => "session-start",
    };
    let start = event(pair, agent, "SubagentStart").into();
    assert!(stdout(pair.native(0, h, entry, start, Capture)).contains("SQUEAL"));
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
        let agents = ["reads", "edits", "shell", "one", "two", "three"];
        for agent in agents.into_iter().chain(["later", "last"]) {
            starts(pair, h, agent);
        }
        if h == ClaudeCode {
            assert_eq!(call(pair, h, "later", "Bash", || ()), "");
            std::thread::sleep(std::time::Duration::from_millis(2100));
        }
        assert_eq!(call(pair, h, "last", "Bash", || ()), "");
        assert_eq!(stops(pair, h, "last"), "");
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
        // The last command of one wrote after its end, and it comes back.
        starts(pair, h, "last");
        let told = call(pair, h, "later", "Read", || ());
        assert_eq!(told.contains("FAIL"), h == ClaudeCode, "{told}");
        let later = (h == ClaudeCode).then_some("later");
        for agent in ["edits", "shell", "last"].into_iter().chain(later) {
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

/// Another session starts the daemon again. `n`: how many there were then.
fn restart(pair: &mut Pair<'_>, h: Harness, n: usize) -> Live {
    let root = pair.roots[0].name();
    let start = inputs::session_start(&format!("later {n}"), root, "startup");
    let mut call = pair.native(0, h, "session-start", start, Capture);
    pair.launcher.wait(n, &mut call);
    pair.launcher.release();
    stdout(call);
    pair.connect(n, 0)
}

/// Both ran while this build did not: no daemon, or one of an older build,
/// which tells a subagent everything and leaves the records of its silence.
fn unwatched(h: Harness, edit: &str) {
    const ROWS: &str = "SELECT key,value FROM meta WHERE key GLOB 'reader:*'";
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        register(pair, h);
        for agent in ["runs", "reads", "rests", "edits"] {
            starts(pair, h, agent);
            assert_eq!(call(pair, h, agent, "Read", || ()), "");
        }
        assert_eq!(stops(pair, h, "rests"), "");
        let mut before = event(pair, "runs", "PreToolUse");
        before.insert("tool_name", "Bash");
        before.insert("tool_input", object! {"command"=>"true"});
        let before = pair.native(0, h, "pre-tool-use", before.into(), Capture);
        assert_eq!(stdout(before), "");
        pair.shutdown(d);
        pair.roots[0].edit("broken", "while nobody watched");
        let path = pair.scratch.database(StoreKind::Main).unwrap();
        let store = || rusqlite::Connection::open(&path).unwrap();
        let kept: (String, String) = (store())
            .query_row(ROWS, [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        store()
            .execute("DELETE FROM meta WHERE key=?", [&kept.0])
            .unwrap();
        let d = restart(pair, h, 2);
        pair.produced(&d, 0, 1, 1);
        let told = call(pair, h, "edits", edit, || ());
        assert!(told.contains("PASS -> FAIL"), "{told}");
        pair.shutdown(d);
        store()
            .execute(
                "INSERT INTO meta(key,value) VALUES(?,?)",
                [&kept.0, &kept.1],
            )
            .unwrap();
        let d = restart(pair, h, 3);
        pair.roots[0].until(&d.server, |v| {
            v["files"][0]["current"].as_bool() == Some(true) && v["files"][0]["known"]["fail"] == 1
        });
        let told = after(pair, h, "runs", "Bash") + &call(pair, h, "runs", "Bash", || ());
        assert_eq!(told.matches("PASS -> FAIL").count(), 1, "{told}");
        let told = call(pair, h, "reads", "Read", || ());
        assert!(told.contains("PASS -> FAIL"), "{told}");
        starts(pair, h, "rests");
        pair.roots[0].edit("good", "again");
        pair.produced(&d, 0, 2, 0);
        for agent in ["runs", "reads", "rests", "edits"] {
            let told = call(pair, h, agent, "Read", || ());
            assert!(told.contains("FAIL -> PASS"), "{agent}: {told}");
        }
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn a_subagent_that_was_not_watched_all_the_time_hears_everything() {
    unwatched(ClaudeCode, "Edit");
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn and_so_does_one_in_codex() {
    unwatched(Codex, "apply_patch");
}

#[path = "resume.rs"]
mod resume;
