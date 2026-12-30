//! 032-1177. A failed start rests the files, but the project has a failure.
use super::repo;

fn fixture(config: &str) -> super::Repo {
    let r = repo("", "");
    r.put(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
    );
    r.put("vitest.config.mjs", config);
    r.put(
        "setup.mjs",
        "import fs from 'node:fs';export default function(){\
        if(!fs.existsSync('../ready'))throw Error('missing service')}",
    );
    r
}

#[test]
#[ignore = "requires pnpm install"]
fn global_setup_fails_once_and_recovers_across_a_restart() {
    let r = fixture("export default {test:{globalSetup:['./setup.mjs']}};");
    let all = ["run", "--all", "--wait", "20000"];
    let transitions = || {
        r.db().query_row(
            "SELECT group_concat(kind || ':' || to_outcome) FROM (
             SELECT c.kind, t.to_outcome FROM transitions t JOIN checks c ON t.check_id=c.id ORDER BY t.id)",
            [], |row| row.get::<_, Option<String>>(0)
        ).unwrap()
    };
    for _ in 0..2 {
        let text = r.cli(&all, 3);
        assert!(
            text.contains("setup.mjs") && text.contains("missing service"),
            "{text}"
        );
        let status = r.json(&["status", "--full", "--json"], 0);
        let failures = status["knownFailures"].as_array().unwrap();
        assert_eq!(failures.len(), 1, "{status}");
        assert_eq!(failures[0]["check"]["kind"], "setup", "{status}");
        assert_eq!(failures[0]["check"]["testPath"], "setup.mjs");
        assert!(
            failures[0]["summary"]
                .as_str()
                .unwrap()
                .contains("missing service")
        );
        assert_eq!(transitions().as_deref(), Some("setup:fail"));
        assert_eq!(
            r.db()
                .query_row("SELECT count(*) FROM results", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
    let why = r.cli(&["retry", "setup.mjs"], 1);
    assert!(why.contains("setup.mjs is a global setup"), "{why}");
    r.cli(&["stop"], 0);
    r.put("../ready", "yes");
    r.cli(&all, 0);
    let status = r.json(&["status", "--full", "--json"], 0);
    assert!(
        status["knownFailures"].as_array().unwrap().is_empty(),
        "{status}"
    );
    assert_eq!(transitions().as_deref(), Some("setup:fail,setup:pass"));
}

fn hook(r: &super::Repo, name: &str, event: &str) -> String {
    use squeal_json::{array, object, to_string};
    use std::{io::Write, process::Stdio};
    let body = object! {
        "session_id" => "setup",
        "source" => "startup",
        "cwd" => r.root.to_str().unwrap(),
        "hook_event_name" => event,
        "tool_calls" => array![object!{"tool_name"=>"Edit"}]
    };
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["hook", "claude-code", name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(to_string(&body).as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
#[ignore = "requires pnpm install"]
fn stop_tells_the_setup_once_and_a_sibling_project_still_runs() {
    let r = fixture(
        r#"export default {test:{projects:[
      {test:{name:'broken',include:['a.test.mjs'],globalSetup:['./setup.mjs']}},
      {test:{name:'healthy',include:['a.test.mjs']}}
    ]}};"#,
    );
    r.cli(&["start"], 0);
    hook(&r, "session-start", "SessionStart");
    hook(&r, "user-prompt-submit", "UserPromptSubmit");
    let post = || hook(&r, "post-tool-batch", "PostToolBatch");
    post();
    let text = r.cli(&["run", "--all", "--wait", "20000"], 3);
    assert!(
        text.contains("1 test file without a current result"),
        "{text}"
    );
    let project: String = r
        .db()
        .query_row(
            "SELECT c.project FROM results r JOIN checks c ON r.check_id=c.id
         WHERE c.kind='test' AND r.outcome='pass'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(project, "healthy");
    let stop = hook(&r, "stop", "Stop");
    assert!(
        stop.contains("FAIL  [broken] setup.mjs (global setup)")
            && stop.contains("missing service"),
        "{stop}"
    );
    assert!(!post().contains("missing service"));
    r.put("../ready", "yes");
    r.cli(&["retry", "a.test.mjs"], 0);
    super::until(|| {
        r.db()
            .query_row(
                "SELECT count(*) FROM transitions WHERE kind='fail-to-pass'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap()
            == 1
    });
    let pass = post();
    assert!(
        pass.contains("PASS  [broken] setup.mjs (global setup)"),
        "{pass}"
    );
    assert!(!hook(&r, "stop", "Stop").contains("setup.mjs"));
}
