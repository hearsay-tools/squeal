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

/// 032-1415. It fails for two files and is told once, also over more edits and
/// a restart. Then it works, and an edit that reaches no test brings both back.
#[test]
#[ignore = "requires pnpm install"]
fn any_edit_brings_back_what_a_broken_setup_held_up() {
    let r = fixture("export default {test:{globalSetup:['./setup.mjs']}};");
    r.put(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
    );
    r.put(
        "setup.mjs",
        "import fs from 'node:fs';export default function(){\
        fs.appendFileSync('../starts','x');\
        if(!fs.existsSync('../ready'))throw Error('missing service')}",
    );
    let starts = || std::fs::read_to_string(r.root.join("../starts")).map_or(0, |s| s.len());
    let failures = || {
        let status = r.json(&["status", "--full", "--json"], 0);
        status["knownFailures"].as_array().unwrap().len()
    };
    r.cli(&["start"], 0);
    hook(&r, "session-start", "SessionStart");
    hook(&r, "user-prompt-submit", "UserPromptSubmit");
    let post = || hook(&r, "post-tool-batch", "PostToolBatch");
    super::until(|| starts() == 1 && failures() == 1);
    let mut told = post();
    for n in 0..3 {
        r.put("other.mjs", &format!("export default {n};"));
        super::until(|| {
            told += &post();
            starts() == n + 2
        });
        let text = r.cli(&["status"], 0);
        assert!(text.contains("FAIL  setup.mjs"), "{text}");
        assert!(text.contains("not current: 2 of 2 test files"), "{text}");
        told += &post();
    }
    assert_eq!(told.matches("FAIL  setup.mjs").count(), 1, "{told}");
    assert!(!told.contains("PASS") && !told.contains("passed"), "{told}");
    r.cli(&["stop"], 0);
    r.cli(&["start"], 0);
    super::until(|| starts() == 5);
    assert_eq!(failures(), 1);
    assert!(!post().contains("setup.mjs"));
    r.put("../ready", "yes");
    r.put("other.mjs", "export default 'last';");
    let mut told = String::new();
    super::until(|| {
        told += &post();
        r.db()
            .query_row("SELECT count(*) FROM results", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
            >= 2
    });
    assert_eq!(failures(), 0);
    told += &post();
    assert_eq!(told.matches("PASS  setup.mjs").count(), 1, "{told}");
    assert_eq!(starts(), 6);
}

/// 032-1415. It writes what the tests read before it fails, so at the end the files
/// are not as they were at its start. It is told all the same, with what starts it.
#[test]
#[ignore = "requires pnpm install"]
fn a_broken_setup_that_wrote_a_module_says_what_starts_it_again() {
    let r = fixture("export default {test:{globalSetup:['./setup.mjs']}};");
    let test = "import './made.mjs';import {it} from 'vitest';it('a',()=>{});";
    r.put("a.test.mjs", test);
    r.put("made.mjs", "export default 0;");
    r.put("../ready", "yes");
    r.cli(&["run", "--all", "--wait", "20000"], 0);
    hook(&r, "session-start", "SessionStart");
    hook(&r, "user-prompt-submit", "UserPromptSubmit");
    hook(&r, "post-tool-batch", "PostToolBatch");
    r.put(
        "setup.mjs",
        "import fs from 'node:fs';export default async()=>{\
        fs.writeFileSync('made.mjs','export default '+Date.now());\
        await new Promise(r=>setTimeout(r,1500));throw Error('missing service')}",
    );
    let mut told = String::new();
    super::until(|| {
        told += &hook(&r, "post-tool-batch", "PostToolBatch");
        told.contains("missing service")
    });
    let again = "the next edit or `squeal run --all --wait` starts";
    assert!(told.contains(again), "{told}");
    let text = r.cli(&["status"], 0);
    let waits = text.lines().find(|l| l.contains("global setup failed"));
    assert!(waits.is_some_and(|l| l.contains(again)), "{text}");
    assert!(!text.contains("nothing queued"), "{text}");
}
