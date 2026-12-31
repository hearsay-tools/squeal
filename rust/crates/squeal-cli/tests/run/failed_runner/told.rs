//! 032-1276: a running session hears that a runner stopped listing, at its next
//! hook and once. It heard nothing, and no failure of the tests after it.
use super::*;
use squeal_json::{object, to_string};
use std::{
    io::Write,
    process::{Child, Stdio},
    thread::sleep,
    time::Duration,
};

const BROKEN: &str = "config is broken";

struct Session<'a>(&'a Repo, &'static str);

impl Session<'_> {
    fn spawn(&self, name: &str, event: &str) -> Child {
        self.spawn_with(name, event, object! {})
    }
    fn spawn_with(&self, name: &str, event: &str, extra: Value) -> Child {
        let Self(repo, harness) = self;
        let tool = vec![object! {"tool_name"=>"Edit"}];
        let mut payload = object! {"cwd"=>".",
        "session_id"=>"told","hook_event_name"=>event,"source"=>"startup","prompt"=>"go","tool_name"=>"Edit","tool_calls"=>tool};
        if let (Value::Object(p), Value::Object(e)) = (&mut payload, extra) {
            for (k, v) in e.iter() {
                p.insert(k.clone(), v.clone());
            }
        }
        let mut child = repo
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
            .args(["hook", harness, name])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(to_string(&payload).as_bytes()).unwrap();
        child
    }
    fn hook(&self, name: &str, event: &str) -> String {
        let out = self.spawn(name, event).wait_with_output().unwrap();
        assert!(matches!(out.status.code(), Some(0 | 2)), "{name}: {out:?}");
        [out.stdout, out.stderr].concat().escape_ascii().to_string()
    }
    /// What it hears first is of the start, such as the counted complexity.
    fn start(&self) {
        self.hook("session-start", "SessionStart");
        until(|| !self.tool().contains("SQUEAL"));
        self.quiet();
    }
    fn tool(&self) -> String {
        match self.1 {
            "codex" => self.hook("post-tool-use", "PostToolUse"),
            _ => self.hook("post-tool-batch", "PostToolBatch"),
        }
    }
    /// The first answer that is not silent.
    fn hears(&self) -> String {
        let mut said = String::new();
        until(|| {
            said = self.tool();
            said.contains("SQUEAL")
        });
        said
    }
    /// Nothing more is said, though the runner is tried again meanwhile.
    fn quiet(&self) {
        for _ in 0..8 {
            let said = self.tool();
            assert!(!said.contains("SQUEAL"), "{said}");
            sleep(Duration::from_millis(400));
        }
    }
}

fn once(said: &str, parts: &[&str]) {
    for part in parts {
        assert_eq!(said.matches(part).count(), 1, "{part}: {said}");
    }
}

/// The session breaks its own config, repairs it and breaks a test.
fn breaks_the_config(harness: &'static str) {
    let r = Repo::new();
    let _ = fs::remove_file(r.root.join("x.test.mjs"));
    r.only_vitest("cache:false", "");
    r.put("squeal.config.json", &config(""));
    let test = |body: &str| format!("import {{it}} from 'vitest'; it('v',()=>{{{body}}});");
    r.put("v.test.mjs", &test(""));
    r.cli(&["warmup"], 0);
    r.cli(&["status", "--wait", "20000", "v.test.mjs"], 0);
    let s = Session(&r, harness);
    s.start();
    let good = fs::read_to_string(r.root.join("vitest.config.mjs")).unwrap();
    r.put(
        "vitest.config.mjs",
        &format!("throw Error('{BROKEN}');{good}"),
    );
    let said = s.hears();
    once(
        &said,
        &[
            "the vitest runner could not list its test files",
            BROKEN,
            "names the cause",
        ],
    );
    s.quiet();
    assert!(!s.hook("stop", "Stop").contains(BROKEN));
    // A test that fails after the break is told, once the runner lists again.
    r.put("v.test.mjs", &test("throw Error('red')"));
    r.put("vitest.config.mjs", &good);
    let mut said = String::new();
    // An early hook says first that no test reads the config.
    while !said.contains("red") {
        said = s.hears();
        assert!(!said.contains(BROKEN), "{said}");
    }
    s.quiet();
}

#[test]
#[ignore = "requires pnpm install"]
fn claude_code_hears_once_that_its_edit_broke_the_vitest_config() {
    breaks_the_config("claude-code");
}

#[test]
#[ignore = "requires pnpm install"]
fn codex_hears_once_that_its_edit_broke_the_vitest_config() {
    breaks_the_config("codex");
}

/// Only the project whose Node is gone, though no file changed.
#[test]
fn a_session_hears_that_a_node_test_project_lost_its_node() {
    for harness in ["claude-code", "codex"] {
        let r = own(APP, &["one"]);
        r.cli(&["warmup"], 0);
        r.cli(
            &["status", "--wait", "20000", "one.spec.mjs", "x.test.mjs"],
            0,
        );
        let s = Session(&r, harness);
        s.start();
        gone(&r, "one");
        let said = s.hears();
        once(&said, &[GONE]);
        assert!(!said.contains("project app"), "{said}");
        s.quiet();
        r.put("x.test.mjs", FAIL);
        let said = s.hears();
        assert!(
            said.contains("x.test.mjs") && !said.contains(GONE),
            "{said}"
        );
        s.quiet();
        back(&r, "one");
        s.quiet();
    }
}

/// The last edit of a turn. No tool call comes after it.
#[test]
fn the_end_of_a_turn_tells_what_broke_in_it() {
    let r = own(APP, &["one"]);
    r.cli(&["warmup"], 0);
    r.cli(
        &["status", "--wait", "20000", "one.spec.mjs", "x.test.mjs"],
        0,
    );
    let s = Session(&r, "claude-code");
    s.start();
    gone(&r, "one");
    until(|| status(&r, &[], 0).get("failedRunners").is_some());
    let said = s.hook("stop", "Stop");
    once(&said, &[GONE]);
    s.quiet();
}

/// The turn ended while a test ran, and only the waiter is left.
#[test]
fn the_waiter_of_an_ended_turn_tells_what_broke_after_it() {
    let r = own(APP, &["one"]);
    r.cli(&["warmup"], 0);
    let s = Session(&r, "claude-code");
    s.start();
    let gate = "import t from 'node:test';import fs from 'node:fs';t('x',async()=>{while(!fs.existsSync('../go'))await new Promise(r=>setTimeout(r,20))});";
    r.put("x.test.mjs", gate);
    until(|| status(&r, &[], 0)["pending"].as_i64() != Some(0) && s.tool().is_empty());
    s.hook("stop", "Stop");
    let mut waiter = s.spawn("waiter", "Stop");
    sleep(Duration::from_millis(600));
    assert!(waiter.try_wait().unwrap().is_none());
    gone(&r, "one");
    until(|| waiter.try_wait().unwrap().is_some());
    let out = waiter.wait_with_output().unwrap();
    let said = [out.stdout, out.stderr].concat().escape_ascii().to_string();
    fs::write(r.root.join("../go"), "").unwrap();
    once(&said, &[GONE]);
    s.quiet();
}

/// 032-900: it hears no failure either, and leaves both to the main session.
#[test]
fn a_subagent_that_only_reads_hears_nothing_of_it() {
    let r = own(APP, &["one"]);
    r.cli(&["warmup"], 0);
    let s = Session(&r, "claude-code");
    s.start();
    let child = |name: &str, event: &str| {
        let who = object! {"agent_id"=>"child","agent_type"=>"general","tool_name"=>"Read","tool_input"=>object!{},"tool_calls"=>vec![object!{"tool_name"=>"Read"}]};
        let out = s.spawn_with(name, event, who).wait_with_output().unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let start = child("session-start", "SubagentStart");
    assert!(start.contains("SQUEAL"), "{start}");
    child("pre-tool-use", "PreToolUse");
    child("post-tool-batch", "PostToolBatch");
    gone(&r, "one");
    until(|| status(&r, &[], 0).get("failedRunners").is_some());
    for _ in 0..3 {
        child("pre-tool-use", "PreToolUse");
        let said = child("post-tool-batch", "PostToolBatch");
        assert!(!said.contains(GONE), "{said}");
    }
    once(&s.hears(), &[GONE]);
}
