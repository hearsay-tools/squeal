//! What a running daemon has queued is in its memory: the store learns it when
//! the daemon stops. Status must tell it all the same (032-575).
use super::{Repo, readers::readers_with};
use squeal_json::{Value, object, to_string};
use std::{
    fs,
    io::Write,
    process::Stdio,
    time::{Duration, Instant},
};

/// `readers` tests of `lib.mjs` beside its own, and a manual group's one.
fn ready(r: &Repo, readers: usize) {
    let config = r#"{"runner":{"tierSize":2},"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["*.node.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","at":"manual"}]}"#;
    fs::write(
        r.root.join("m.node.mjs"),
        "import test from 'node:test';import {x} from './lib.mjs';test('m',()=>{if(x!==1)throw Error('x')});\n",
    )
    .unwrap();
    readers_with(r, readers, 0, config);
}

/// An edit that leaves a manual group's file and most fast readers queued.
fn edit(r: &Repo) {
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // edited\n").unwrap();
    let own = r.status(&["--wait=60000", "lib.test.mjs"], 0);
    assert_eq!(own["selection"]["result"], "pass", "{own}");
}

fn suite(v: &Value) -> &Value {
    let tiers = v["groupTiers"].as_array().unwrap();
    tiers.iter().find(|t| t["name"] == "suite").unwrap()
}

#[test]
#[ignore = "requires pnpm install"]
fn status_names_what_the_running_daemon_has_queued() {
    let r = Repo::new();
    ready(&r, 8);
    edit(&r);
    // Its own tiers end; the rest waits for a quiet worktree.
    let end = Instant::now() + Duration::from_secs(30);
    let live = loop {
        let v = r.status(&[], 0);
        if v["testFilesByPhase"]["running"] == Value::Int(0) {
            break v;
        }
        assert!(Instant::now() < end, "{v}");
    };
    assert_eq!(suite(&live)["pending"], Value::Int(1), "{live}");
    assert_eq!(suite(&live)["notRun"], Value::Int(0), "{live}");
    let phases = &live["testFilesByPhase"];
    assert_eq!(phases["onRequest"], Value::Int(1), "{live}");
    assert!(phases["queued"].as_i64().unwrap() > 3, "{live}");
    assert_eq!(live["testFileCounts"]["stale"], Value::Int(0), "{live}");
    assert_eq!(live["counts"]["stale"], Value::Int(0), "{live}");
    assert!(live["unknownTestFiles"].is_null(), "{live}");
    let text = r.run(&["status", "--full"], 0);
    assert!(!text.contains("not queued"), "{text}");
    assert!(!text.contains("nothing queued"), "{text}");
    assert!(!text.contains("may already"), "{text}");

    // Work that will run by itself is still open: not quiet.
    let wait = r.status(&["--wait=1500"], 0);
    assert_eq!(wait["wait"]["outcome"], "timeout", "{wait}");

    // The daemon writes its queue as it stops: the same files, the same counts.
    r.stop();
    let end = Instant::now() + Duration::from_secs(10);
    let stopped = loop {
        let v = r.status(&[], 0);
        if v["daemon"]["state"] != "alive" || Instant::now() > end {
            break v;
        }
    };
    for field in [
        "counts",
        "testFileCounts",
        "testFilesByPhase",
        "testsByPhase",
    ] {
        assert_eq!(live[field], stopped[field], "{field}\n{live}\n{stopped}");
    }
    assert_eq!(suite(&stopped)["pending"], Value::Int(1), "{stopped}");
}

#[test]
#[ignore = "requires pnpm install"]
fn a_daemon_that_does_not_answer_is_not_taken_for_an_empty_queue() {
    let r = Repo::new();
    ready(&r, 8);
    r.stop();
    let mut daemon = r.start();
    edit(&r);
    let pid = daemon.id();
    let signal = |name: &str| {
        let ok = r.cmd("kill").args([name, &pid.to_string()]).status();
        assert!(ok.unwrap().success());
    };
    signal("-STOP");
    let out = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["status", "--full"])
        .output();
    signal("-CONT");
    let text = String::from_utf8(out.unwrap().stdout).unwrap();
    assert!(text.contains("may already"), "{text}");
    assert!(!text.contains("has not queued"), "{text}");
    assert!(!text.contains("nothing queued"), "{text}");
    r.stop();
    daemon.wait().unwrap();
}

#[test]
#[ignore = "requires pnpm install"]
fn a_group_that_waits_for_a_request_keeps_no_wait_open() {
    let r = Repo::new();
    ready(&r, 0);
    edit(&r);
    let v = r.status(&["--wait=20000"], 0);
    assert_eq!(v["wait"]["outcome"], "quiet", "{v}");
    assert_eq!(suite(&v)["pending"], Value::Int(1), "{v}");
}

fn hook(r: &Repo, session: &str, name: &str, event: &str) -> String {
    let payload = object! {
        "cwd"=>r.root.to_str().unwrap(), "session_id"=>session, "hook_event_name"=>event,
        "source"=>"startup", "prompt"=>"go on"
    };
    let mut child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["hook", "claude-code", name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(to_string(&payload).as_bytes()).unwrap();
    drop(input);
    String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
}

#[test]
#[ignore = "requires pnpm install"]
fn a_hook_names_queued_files_or_leaves_it_open() {
    let r = Repo::new();
    ready(&r, 8);
    // The group has one file that no run knows: idle, nothing has queued it.
    let idle = hook(&r, "a", "session-start", "SessionStart");
    assert!(!idle.contains("may already"), "{idle}");
    fs::write(r.root.join("lib.mjs"), "export const x = 2;\n").unwrap();
    let own = r.status(&["--wait=60000", "lib.test.mjs"], 1);
    assert_eq!(own["selection"]["result"], "fail", "{own}");
    let told = hook(&r, "a", "user-prompt-submit", "UserPromptSubmit");
    assert!(told.contains("PASS -> FAIL"), "{told}");
    assert!(told.contains("suite: 1 test file; 1 pending"), "{told}");
    // A new session reads the record alone, which has no queue.
    let start = hook(&r, "b", "session-start", "SessionStart");
    assert!(start.contains("suite: 1 test file"), "{start}");
    for text in [&told, &start] {
        assert!(!text.contains("not queued"), "{text}");
    }
}
