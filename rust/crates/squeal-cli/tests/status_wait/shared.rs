//! 032-1223: the same test file, asked for by name in two worktrees with equal
//! contents. One request a file and key, but none of them ends without a
//! verdict that the other one has.
use super::{Repo, guard::configure_lookup, readers::readers_with};
use squeal_json::{Value, parse};
use std::{
    fs,
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

struct Two {
    r: Repo,
    b: PathBuf,
}

impl Two {
    /// Both are open and have listed the test, and it has run in neither.
    fn new(body: &str) -> Self {
        let r = configure_lookup();
        fs::write(r.root.join("x.test.mjs"), body).unwrap();
        for args in [
            &["add", "x.test.mjs", "squeal.config.json"][..],
            &[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.org",
                "commit",
                "-qm",
                "one",
            ],
            &["worktree", "add", "-q", "--detach", "../b"],
        ] {
            assert!(r.cmd("git").args(args).status().unwrap().success());
        }
        let b = r.home.join("b");
        fs::create_dir(b.join("node_modules")).unwrap();
        let two = Self { r, b };
        two.r.run(&["start"], 0);
        assert!(two.in_b(&["start"]).status().unwrap().success());
        two.until("SELECT count(key) FROM test_file_keys", 2);
        assert_eq!(
            two.count("SELECT count(DISTINCT key) FROM test_file_keys"),
            1
        );
        assert_eq!(two.runs(), 0);
        two
    }
    fn in_b(&self, args: &[&str]) -> Command {
        let mut cmd = self.r.cmd(env!("CARGO_BIN_EXE_squeal"));
        cmd.current_dir(&self.b).args(args);
        cmd
    }
    fn ask_b(&self, wait: &str) -> Child {
        self.in_b(&["status", "--json", wait, "x.test.mjs"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }
    fn count(&self, sql: &str) -> i64 {
        let path = self.r.root.join(".git/squeal/store.sqlite");
        let db = rusqlite::Connection::open(path).unwrap();
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        db.query_row(sql, [], |r| r.get(0)).unwrap()
    }
    #[track_caller]
    fn until(&self, sql: &str, n: i64) {
        let end = Instant::now() + Duration::from_secs(20);
        while self.count(sql) != n {
            assert!(Instant::now() < end, "{sql}: {}", self.count(sql));
            std::thread::sleep(Duration::from_millis(30));
        }
    }
    fn runs(&self) -> i64 {
        self.count("SELECT count(*) FROM runs")
    }
}

#[track_caller]
fn ended(child: Child, code: i32) -> Value {
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    parse(std::str::from_utf8(&out.stdout).unwrap()).unwrap()
}

/// Waits until `done` lies beside the worktrees, and says that it runs.
const GATE: &str = r#"import test from 'node:test'; import fs from 'node:fs'; import path from 'node:path';
    test('gate', async () => {
      fs.writeFileSync('../started-'+path.basename(process.cwd()), '');
      for (let i=0; i<600 && !fs.existsSync('../done'); i++)
        await new Promise(resolve => setTimeout(resolve,50));
    });"#;

#[test]
fn the_second_worktree_takes_what_the_first_was_just_told() {
    let two = Two::new("import test from 'node:test'; test('x',()=>{});");
    two.r.status(&["--wait=20000", "x.test.mjs"], 0);
    let b = ended(two.ask_b("--wait=20000"), 0);
    assert_eq!(b["selection"]["testFiles"][0]["state"], "current", "{b}");
    assert!(b["selection"]["asked"].is_null(), "{b}");
    assert_eq!(two.runs(), 1, "taken from the store, not run again");
}

#[test]
fn the_second_worktree_waits_for_the_run_of_the_first() {
    let two = Two::new(GATE);
    let a = (two.r.cmd(env!("CARGO_BIN_EXE_squeal")))
        .args(["status", "--json", "--wait=30000", "x.test.mjs"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    two.until(
        "SELECT count(*) FROM test_file_keys WHERE pending='running'",
        1,
    );
    // It says so when the time is over, and asks for no run of its own.
    let short = ended(two.ask_b("--wait=1500"), 3);
    assert_eq!(short["wait"]["outcome"], "timeout", "{short}");
    assert!(short["selection"]["asked"].is_null(), "{short}");
    let b = two.ask_b("--wait=30000");
    std::thread::sleep(Duration::from_millis(1500));
    fs::write(two.r.home.join("done"), "").unwrap();
    ended(a, 0);
    ended(b, 0);
    assert!(!two.r.home.join("started-b").exists());
    assert_eq!(two.runs(), 1);
}

/// 001-170: the failure of another worktree is run here before it counts. The
/// request of the first one stood in the way of that run for ever.
#[test]
fn the_second_worktree_runs_what_failed_in_the_first() {
    let two = Two::new("import test from 'node:test'; test('x',()=>{throw Error('ouch')});");
    let ran = "SELECT count(DISTINCT worktree_id) FROM runs";
    two.r.status(&["--wait=20000", "x.test.mjs"], 1);
    assert_eq!(two.count(ran), 1);
    ended(two.ask_b("--wait=20000"), 1);
    assert_eq!(two.count(ran), 2);
    // Now it has a verdict of its own.
    let runs = two.runs();
    ended(two.ask_b("--wait=20000"), 1);
    two.r.status(&["--wait=20000", "x.test.mjs"], 1);
    assert_eq!(two.runs(), runs);
}

/// A run that saves no result is asked for once, however many wait for it.
#[test]
#[ignore = "requires pnpm install"]
fn a_file_that_never_gets_a_result_is_not_run_by_each_wait() {
    let r = Repo::new();
    readers_with(
        &r,
        0,
        0,
        r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
    );
    // No key holds what is in the folder `.git`.
    let body = "import {it} from 'vitest';import fs from 'node:fs';it('x',()=>{fs.readdirSync('.git')});\n";
    fs::write(r.root.join("g.test.mjs"), body).unwrap();
    let runs = || {
        let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
        db.query_row("SELECT count(*) FROM runs", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    let mut seen = vec![];
    for _ in 0..4 {
        r.run(&["status", "--wait=20000", "g.test.mjs"], 3);
        seen.push(runs());
    }
    // The edit, and one request, each with its own tries.
    assert_eq!(seen[1], seen[3], "{seen:?}");
}

/// The stable release writes the states anew and leaves their proof as it was.
/// After the way back the stored result counts again, without a run.
#[test]
fn states_that_another_version_wrote_do_not_hide_the_stored_result() {
    let two = Two::new("import test from 'node:test'; test('x',()=>{});");
    let current = "SELECT count(DISTINCT worktree_id) FROM known_states WHERE validity='current'";
    two.r.status(&["--wait=20000", "x.test.mjs"], 0);
    ended(two.ask_b("--wait=20000"), 0);
    two.until(current, 2);
    two.r.run(&["stop"], 0);
    assert!(two.in_b(&["stop"]).status().unwrap().success());
    let db = rusqlite::Connection::open(two.r.root.join(".git/squeal/store.sqlite")).unwrap();
    let other = "UPDATE known_states SET observed_at=observed_at+1,validity='stale'";
    assert!(db.execute(other, []).unwrap() > 0);
    drop(db);
    two.r.run(&["start"], 0);
    assert!(two.in_b(&["start"]).status().unwrap().success());
    two.until(current, 2);
    assert_eq!(two.runs(), 1);
}
