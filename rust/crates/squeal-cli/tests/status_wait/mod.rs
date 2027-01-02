mod alive;
mod behind;
mod boundary;
mod busy;
mod came_back;
mod commands;
mod crowd;
mod edit;
mod edits;
mod first_part;
mod goes_on;
mod guard;
mod imported;
mod kept;
mod late;
mod left_out;
mod lint;
mod locked;
mod looks;
mod merge;
mod moments;
mod move_up;
mod movement;
mod named_proof;
mod no_result;
mod pace;
mod partial;
mod pruned;
mod queue;
mod readers;
mod refused_start;
mod relay;
mod remote;
mod restart;
mod shared;
mod taken_over;
mod uncovered;
mod unlisted;
mod unseen;
mod warm;
use std::process::Command;

#[test]
fn no_store_is_not_a_pass() {
    let scratch = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
        .current_dir(scratch.path())
        .env_clear()
        .env("HOME", scratch.path())
        .args(["status", "test.js", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"available\": false"));
}

use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use squeal_json::{Value, parse};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

struct Repo {
    _dir: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
}
impl Repo {
    fn new() -> Self {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let home = dir.path().canonicalize().unwrap();
        let root = home.join("repo");
        fs::create_dir(&root).unwrap();
        let repo = Repo {
            _dir: dir,
            root,
            home,
        };
        assert!(
            repo.cmd("git")
                .args(["init", "-q"])
                .status()
                .unwrap()
                .success()
        );
        crate::daemon::seed(&repo.root, &repo.home);
        repo
    }
    fn cmd(&self, bin: &str) -> Command {
        let mut cmd = Command::new(bin);
        // A test can put a stand-in for a command there.
        let mut path = self.home.join("bin").into_os_string();
        path.push(":");
        path.push(std::env::var_os("PATH").unwrap());
        cmd.env_clear()
            .env("PATH", path)
            .env("HOME", &self.home)
            .env("TMPDIR", &self.home)
            .env("XDG_RUNTIME_DIR", &self.home)
            .current_dir(&self.root);
        cmd
    }
    fn run(&self, args: &[&str], code: i32) -> String {
        let out = self
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
        String::from_utf8(out.stdout).unwrap()
    }
    fn status(&self, args: &[&str], code: i32) -> Value {
        let out = self.run(&[&["status", "--json"][..], args].concat(), code);
        parse(&out).unwrap()
    }
    fn start(&self) -> std::process::Child {
        let child = self
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .args(["daemon", "."])
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        while self.layout().is_none_or(|s| socket::ping(&s, end).is_err()) {
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(20));
        }
        child
    }
    fn layout(&self) -> Option<Scratch> {
        Scratch::open_live_in(&self.root, Some(self.home.clone())).ok()
    }
    fn stop(&self) {
        let end = Instant::now() + Duration::from_secs(10);
        if let Some(s) = self.layout()
            && let Ok(owner) = socket::ping(&s, end)
        {
            let _ = socket::call(&s, &owner, &Request::Shutdown, end);
        }
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        self.stop();
    }
}

#[test]
fn named_wait_then_snapshot_and_stopped_store() {
    let r = Repo::new();
    let mut child = r.start();
    let pass = r.status(&["--wait", "10000", "x.test.mjs"], 0);
    assert_eq!(pass["selection"], pass["wait"]);
    assert_eq!(pass["selection"]["result"], "pass");
    let plain = r.status(&[], 0);
    assert_eq!(plain["daemon"]["state"], "alive");
    assert!(plain["daemon"]["lastHeartbeatAt"].as_i64().is_some());
    assert_ne!(plain["outstanding"][0]["standing"]["kind"], "no-daemon");
    let full = r.run(&["status", "--full"], 0);
    assert!(full.contains("Daemon: running"), "{full}");
    assert!(!full.contains("No daemon is running"), "{full}");
    let snapshot = r.status(&["."], 0);
    assert_eq!(snapshot["selection"], snapshot["named"]);
    assert_eq!(snapshot["selection"]["paths"][0]["kind"], "directory");
    assert_eq!(snapshot["selection"]["testFiles"][0]["verdict"], "pass");
    assert_eq!(snapshot["selection"]["complete"].as_bool(), Some(true));
    let mixed = r.status(&["missing", "x.test.mjs"], 3);
    assert_eq!(mixed["selection"]["reason"], "unmatched");
    r.stop();
    assert!(child.wait().unwrap().success());
    assert_eq!(r.status(&[], 0)["daemon"]["state"], "down");
    let old = r.status(&["--wait=20", "x.test.mjs"], 3);
    assert_eq!(old["selection"]["reason"], "no-daemon");
    assert_eq!(old["selection"]["testFiles"][0]["verdict"], "pass");
}

// 032-546: a store with 815 imports of 2400 files kept this read busy for minutes.
#[test]
fn named_paths_read_no_import() {
    let r = Repo::new();
    let mut child = r.start();
    r.status(&["--wait", "10000", "x.test.mjs"], 0);
    r.stop();
    assert!(child.wait().unwrap().success());
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
    db.execute_batch(
        r#"INSERT INTO imports VALUES ('i','{"squealVersion":"1","keyFormat":1,"commit":null,"dirty":false,"createdAt":1,"source":{"kind":"local"}}','h',1);
        INSERT INTO import_files SELECT 'i',project,path,'k','e','c','o' FROM test_file_keys;"#,
    )
    .unwrap();
    let full = r.status(&["--full", "x.test.mjs"], 3);
    assert_eq!(full["imports"].as_array().unwrap().len(), 1);
    let named = r.status(&["x.test.mjs"], 3);
    assert_eq!(named["selection"]["testFiles"][0]["verdict"], "pass");
    assert!(named.get("imports").is_none(), "{}", named["imports"]);
}

#[test]
fn fresh_edit_and_focused_answers_are_not_file_verdicts() {
    let r = Repo::new();
    fs::write(r.root.join("lib.mjs"), "export const x = 1;").unwrap();
    fs::write(r.root.join("x.test.mjs"),"import test from 'node:test';import {x} from './lib.mjs'; test('good',()=>{});test('bad',()=>{if(x)throw Error('fresh failure')})").unwrap();
    let mut child = r.start();
    let fail = r.status(
        &[
            "--wait=10000",
            "x.test.mjs",
            "--check",
            "[app] x.test.mjs > bad",
            "--check=other",
        ],
        1,
    );
    let focus = &fail["selection"]["focused"];
    assert_eq!(focus["texts"][0], "bad");
    assert_eq!(focus["testFiles"][0]["source"], "stored");
    assert_eq!(focus["testFiles"][0]["count"]["failed"], 1);
    assert_eq!(
        focus["testFiles"][0]["checks"][0]["summary"],
        "fresh failure"
    );
    let pass = r.status(&["--wait=5000", "x.test.mjs", "--check=good"], 3);
    assert_eq!(pass["selection"]["reason"], "focused");
    assert_eq!(pass["selection"]["focused"]["testFiles"][0]["matched"], 1);
    let source = r.status(&["lib.mjs"], 1);
    assert_eq!(source["selection"]["paths"][0]["kind"], "source");
    let text = r.run(&["status", "--full", "lib.mjs"], 1);
    assert!(
        text.contains("Known failures: 1")
            && !text.contains("no daemon has validated")
            && text.contains("Daemon: running")
            && text.contains("Selected: x.test.mjs")
            && text.contains("fresh failure"),
        "{text}"
    );
    assert_eq!(r.run(&["status", "--check", "bad", "lib.mjs"], 2), "");
    fs::write(r.root.join("lib.mjs"), "export const x = 0;").unwrap();
    let fixed = r.status(&["x.test.mjs", "--wait=10000"], 0);
    assert_eq!(fixed["selection"]["testFiles"][0]["verdict"], "pass");
    let quiet = r.status(&["--wait=5000"], 0);
    assert_eq!(quiet["wait"]["outcome"], "quiet");
    r.stop();
    assert!(child.wait().unwrap().success());
}

#[test]
fn usage_errors_are_not_json() {
    let r = Repo::new();
    for args in [
        vec!["--check=bad"],
        vec!["--check="],
        vec!["--wait"],
        vec!["--wait=-1"],
        vec!["--at", "HEAD"],
        vec!["--wait=20", "--wait=30"],
    ] {
        assert_eq!(r.run(&[&["status", "--json"][..], &args].concat(), 2), "");
    }
    assert!(!r.root.join(".git/squeal").exists());
}

#[test]
fn warmup_starts_joins_and_returns_real_verdicts() {
    let r = Repo::new();
    r.run(&["warmup", "--json"], 2);
    let first = r.run(&["warmup"], 0);
    assert!(
        first.contains("daemon spawned")
            && first.contains("every test file is current with no known failure"),
        "{first}"
    );
    let second = r.run(&["warmup"], 0);
    assert!(
        second.contains("already") && second.contains("1 test file"),
        "{second}"
    );
    fs::write(
        r.root.join("x.test.mjs"),
        "import test from 'node:test'; test('broken',()=>{throw Error('warm failure')});",
    )
    .unwrap();
    let fail = r.run(&["warmup"], 1);
    assert!(
        fail.contains("warm failure") && fail.contains("every test file has a result"),
        "{fail}"
    );
    r.status(&["x.test.mjs"], 1);
}

#[test]
fn setup_warmup_reports_an_observed_file_with_no_ignored_reads() {
    let r = Repo::new();
    let out = r.run(
        &[
            "setup",
            "--yes",
            "--harness",
            "none",
            "--block",
            "none",
            "--no-trust",
            "--slow",
            "x.test.mjs",
        ],
        0,
    );
    assert!(
        out.contains("every test file is current")
            && out.contains(
                "squeal setup: x.test.mjs read no ignored path outside its declared inputs"
            ),
        "{out}"
    );
    r.status(&["x.test.mjs"], 0);
}

#[test]
fn a_deadline_does_not_turn_the_previous_pass_into_a_verdict() {
    let r = Repo::new();
    r.run(&["warmup"], 0);
    // A paused CLI must not let a fixed-delay test finish before its deadline starts.
    fs::write(
        r.root.join("x.test.mjs"),
        r#"
        import test from 'node:test';
        import {existsSync} from 'node:fs';
        test('broken', async()=>{
            const limit = Date.now()+15000;
            while (!existsSync('../release') && Date.now()<limit) {
                await new Promise(r=>setTimeout(r,20));
            }
            throw Error('deadline');
        });
    "#,
    )
    .unwrap();
    let timeout = r.status(&["--wait=100", "x.test.mjs"], 3);
    assert_eq!(timeout["wait"]["outcome"], "timeout");
    assert_eq!(timeout["selection"]["result"], "none");
    fs::write(r.home.join("release"), "").unwrap();
    let fail = r.status(&["--wait=10000", "x.test.mjs"], 1);
    assert_eq!(fail["knownFailures"][0]["summary"], "deadline");
}

#[test]
fn overlapping_paths_select_each_file_once_and_keep_stopped_readers() {
    let r = Repo::new();
    let dir = r.root.join("nested");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("lib.mjs"), "export const x = 1;").unwrap();
    fs::write(
        dir.join("y.test.mjs"),
        "import test from 'node:test';import {x} from './lib.mjs';test('reads',()=>x);",
    )
    .unwrap();
    r.run(&["warmup"], 0);
    let files = r.status(&["nested/lib.mjs", "nested", "./x.test.mjs", "."], 0);
    let sel = &files["selection"];
    assert_eq!(sel["testFiles"].as_array().unwrap().len(), 2);
    assert_eq!(sel["paths"][0]["kind"], "source");
    assert_eq!(sel["paths"][1]["selects"], 1);
    assert_eq!(sel["paths"][3]["selects"], 2);
    fs::write(
        r.root.join("x.test.mjs"),
        "import test from 'node:test';test('unrelated',()=>{throw Error('not selected')});",
    )
    .unwrap();
    r.status(&["--wait=10000", "x.test.mjs"], 1);
    let out = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .current_dir(&dir)
        .args(["status", "--json", "./lib.mjs"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    r.stop();
    let saved = r.status(&["--wait=100", "nested/lib.mjs"], 3);
    assert_eq!(
        saved["selection"]["testFiles"][0]["path"],
        "nested/y.test.mjs"
    );
    assert_eq!(saved["selection"]["complete"].as_bool(), Some(false));
}
