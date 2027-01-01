//! What a running daemon has queued is in its memory: the store learns it when
//! the daemon stops. Status must tell it all the same (032-575).
use super::{Repo, readers::readers_with, relay::Relay};
use squeal_json::{Value, object, to_string};
use std::{
    fs,
    io::Write,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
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

/// The status once an edit's own tiers have ended: the rest waits for a quiet
/// worktree.
fn rested(r: &Repo) -> Value {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let v = r.status(&[], 0);
        if v["testFilesByPhase"]["running"] == Value::Int(0) {
            return v;
        }
        assert!(Instant::now() < end, "{v}");
    }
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
    let live = rested(&r);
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

// 032-688: the plain call named queued files as stale, each with a `retry` to
// run it by hand, beside its own count of what the daemon has queued.
#[test]
#[ignore = "requires pnpm install"]
fn a_named_snapshot_has_queued_files_under_pending() {
    let r = Repo::new();
    ready(&r, 8);
    edit(&r);
    let v = r.status(&["lib.mjs"], 3);
    let sel = &v["selection"];
    assert_eq!(sel["reason"], "pending", "{sel}");
    let files = sel["testFiles"].as_array().unwrap();
    let queued = files.iter().filter(|f| f["reason"] == "queued");
    assert!(queued.clone().count() > 3, "{sel}");
    for f in queued {
        assert_eq!(f["state"], "pending", "{f}");
        assert!(f["next"].is_null() && f["command"].is_null(), "{f}");
    }
    // Only a request starts the manual group's file: that one is not held.
    let own = files.iter().find(|f| f["path"] == "m.node.mjs").unwrap();
    assert_eq!(own["state"], "stale", "{own}");

    let text = r.run(&["status", "lib.mjs"], 3);
    // `edit` ends while a run can still start or run.
    let line = text.lines().find(|l| l.contains(" queued")).unwrap_or("");
    assert!(line.contains(": d"), "{text}");
    assert!(!text.contains("retry d"), "{text}");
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
    let text = r.run(&["status", "--wait=20000"], 0);
    assert!(!text.contains("nothing pending"), "{text}");
    assert!(text.contains("nothing more runs by itself"), "{text}");
    assert!(text.contains("1 test file waits for a request"), "{text}");
}

#[test]
#[ignore = "requires pnpm install"]
fn a_queue_the_daemon_does_not_tell_keeps_the_wait_open() {
    let r = Repo::new();
    ready(&r, 8);
    edit(&r);
    // As for a queue too large to send.
    let relay = Relay::telling(
        &r,
        |_| false,
        |cut| {
            if cut.get("queue").is_some() {
                cut.insert("queue", Value::Null);
            }
        },
    );
    let run = |args: &[&str]| {
        let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
        let out = cmd.env("XDG_RUNTIME_DIR", relay.runtime()).args(args);
        String::from_utf8(out.output().unwrap().stdout).unwrap()
    };
    let v = squeal_json::parse(&run(&["status", "--json", "--wait=1500"])).unwrap();
    let text = run(&["status", "--full", "--wait=1500"]);
    relay.drain();
    let calls = relay.timeline();
    assert_eq!(v["wait"]["outcome"], "timeout", "{v}\n{calls}");
    assert_eq!(v["queueUnknown"], Value::Bool(true), "{v}\n{calls}");
    assert!(
        text.contains("so a run may still be queued"),
        "{text}\n{calls}"
    );
    assert!(!text.contains("none queued"), "{text}");
    assert!(!text.contains("not queued"), "{text}");
}

/// The answer names a file as running, and its timeout is stored while the answer travels.
#[test]
#[ignore = "requires pnpm install"]
fn a_result_stored_after_the_answer_wins() {
    let r = Repo::new();
    let config = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false},"runner":{"timeoutMs":3000}}"#;
    fs::write(r.root.join("squeal.config.json"), config).unwrap();
    r.run(&["warmup"], 0);
    let store = r.root.join(".git/squeal/store.sqlite");
    let timed_out = move || {
        let db = rusqlite::Connection::open(&store).unwrap();
        let sql = "SELECT count(*) FROM known_states WHERE validity='unknown'";
        db.query_row(sql, [], |row| row.get::<_, i64>(0)).unwrap() > 0
    };
    let hang = "import test from 'node:test';test('hang',()=>new Promise(r=>setTimeout(r,20000)));";
    fs::write(r.root.join("x.test.mjs"), hang).unwrap();
    let late = Arc::new(AtomicBool::new(false));
    let seen = late.clone();
    // Hold each answer that names a running file, inside the command's budget of 750 ms, until
    // the timeout is stored.
    let relay = Relay::telling(
        &r,
        |_| false,
        move |cut| {
            let running = |q: &Value| q["running"].as_array().is_some_and(|r| !r.is_empty());
            let by = Instant::now() + Duration::from_millis(500);
            while cut.get("queue").is_some_and(running) && Instant::now() < by {
                if timed_out() {
                    seen.store(true, Ordering::Release);
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        },
    );
    let end = Instant::now() + Duration::from_secs(20);
    let v = loop {
        let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
        let out = cmd
            .env("XDG_RUNTIME_DIR", relay.runtime())
            .args(["status", "--json"])
            .output()
            .unwrap();
        let v = squeal_json::parse(&String::from_utf8_lossy(&out.stdout)).unwrap();
        if late.load(Ordering::Acquire) {
            break v;
        }
        assert!(Instant::now() < end, "{v}\n{}", relay.timeline());
    };
    relay.drain();
    assert_eq!(v["testFilesByPhase"]["running"], Value::Int(0), "{v}");
    assert_eq!(v["testFileCounts"]["unknown"], Value::Int(1), "{v}");
}

pub(super) fn hook(r: &Repo, session: &str, name: &str, event: &str) -> String {
    let payload = object! {
        "cwd"=>r.root.to_str().unwrap(),
        "session_id"=>session, "hook_event_name"=>event, "source"=>"startup", "prompt"=>"go on"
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
    // Beside a run a hook may tell the news of its own files alone: the group's
    // line then comes with the next message that speaks.
    rested(&r);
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
