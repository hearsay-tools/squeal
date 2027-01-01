//! 032-1223: the same test file, asked for by name in two worktrees with equal
//! contents. One request a file and key, but none of them ends without a
//! verdict that the other one has.
use super::{Repo, guard::configure_lookup, readers::readers_with};
use squeal_json::{Value, parse};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

struct Trees {
    r: Repo,
    roots: Vec<PathBuf>,
}

impl Trees {
    /// All are open and have listed the test, and it has run in none.
    fn new(body: &str, names: &[&str]) -> Self {
        let r = configure_lookup();
        fs::write(r.root.join("x.test.mjs"), body).unwrap();
        let git = |args: &[&str]| assert!(r.cmd("git").args(args).status().unwrap().success());
        git(&["add", "x.test.mjs", "squeal.config.json"]);
        let (name, email) = ("user.name=T", "user.email=t@example.org");
        git(&["-c", name, "-c", email, "commit", "-qm", "one"]);
        let mut roots = vec![r.root.clone()];
        for name in names {
            git(&["worktree", "add", "-q", "--detach", &format!("../{name}")]);
            let root = r.home.join(name);
            fs::create_dir(root.join("node_modules")).unwrap();
            roots.push(root);
        }
        let trees = Self { r, roots };
        for root in &trees.roots {
            assert!(trees.at(root, &["start"]).status().unwrap().success());
        }
        let n = trees.roots.len() as i64;
        trees.until("SELECT count(key) FROM test_file_keys", n);
        let keys = "SELECT count(DISTINCT key) FROM test_file_keys";
        assert_eq!(trees.count(keys), 1);
        assert_eq!(trees.runs(), 0);
        trees
    }
    fn two(body: &str) -> Self {
        Self::new(body, &["b"])
    }
    fn at(&self, root: &Path, args: &[&str]) -> Command {
        let mut cmd = self.r.cmd(env!("CARGO_BIN_EXE_squeal"));
        cmd.current_dir(root).args(args);
        cmd
    }
    fn in_b(&self, args: &[&str]) -> Command {
        self.at(&self.roots[1], args)
    }
    fn ask(&self, root: &Path, wait: &str) -> Child {
        self.at(root, &["status", "--json", wait, "x.test.mjs"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }
    fn ask_b(&self, wait: &str) -> Child {
        self.ask(&self.roots[1], wait)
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
    let two = Trees::two("import test from 'node:test'; test('x',()=>{});");
    two.r.status(&["--wait=20000", "x.test.mjs"], 0);
    let b = ended(two.ask_b("--wait=20000"), 0);
    assert_eq!(b["selection"]["testFiles"][0]["state"], "current", "{b}");
    assert!(b["selection"]["asked"].is_null(), "{b}");
    assert_eq!(two.runs(), 1, "taken from the store, not run again");
}

#[test]
fn the_second_worktree_waits_for_the_run_of_the_first() {
    let two = Trees::two(GATE);
    let a = two.ask(&two.r.root, "--wait=30000");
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
    let two = Trees::two("import test from 'node:test'; test('x',()=>{throw Error('ouch')});");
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

/// Every wait looks before any of them can write. One asks, and the others
/// lose the race at the lock, each with a verdict all the same.
#[test]
fn waits_that_start_together_all_get_a_verdict() {
    for (names, held) in [(1, false), (2, false), (1, true), (2, true)] {
        for (body, code) in [
            ("import test from 'node:test'; test('x',()=>{});", 0),
            (
                "import test from 'node:test'; test('x',()=>{throw Error('ouch')});",
                1,
            ),
        ] {
            let trees = Trees::new(body, &["b", "c"][..names]);
            let store = trees.r.root.join(".git/squeal/store.sqlite");
            let db = rusqlite::Connection::open(store).unwrap();
            db.busy_timeout(Duration::from_secs(5)).unwrap();
            if held {
                db.execute_batch("BEGIN IMMEDIATE").unwrap();
            }
            let waits: Vec<_> = (trees.roots.iter())
                .map(|root| trees.ask(root, "--wait=30000"))
                .collect();
            if held {
                std::thread::sleep(Duration::from_millis(1500));
                db.execute_batch("COMMIT").unwrap();
            }
            let codes = waits.into_iter().map(|w| {
                let out = w.wait_with_output().unwrap();
                out.status.code()
            });
            let codes: Vec<_> = codes.collect();
            let why = format!("{names} more, held {held}");
            assert_eq!(codes, vec![Some(code); names + 1], "{why}");
            // A pass serves them all. A failure counts only where it ran.
            let ran = trees.count("SELECT count(DISTINCT worktree_id) FROM runs");
            assert_eq!(ran, if code == 0 { 1 } else { names as i64 + 1 }, "{why}");
            if code == 0 {
                assert_eq!(trees.runs(), 1, "{why}");
            }
        }
    }
}

/// 032-1255: between the look of a wait and its turn at the lock the row can
/// change for a moment, as while the daemon lists the worktree again. The wait
/// then looks again, and asks once the row is back.
#[test]
fn a_row_that_moves_before_the_lock_gets_another_look() {
    let two = Trees::two("import test from 'node:test'; test('x',()=>{});");
    let db = rusqlite::Connection::open(two.r.root.join(".git/squeal/store.sqlite")).unwrap();
    db.busy_timeout(Duration::from_secs(5)).unwrap();
    let id = squeal_store::layout::worktree_id_for(&two.roots[1]).unwrap();
    let set = |pending: Option<&str>| {
        let sql = "UPDATE test_file_keys SET pending=?1 WHERE worktree_id=?2";
        assert_eq!(db.execute(sql, (pending, &id)).unwrap(), 1);
    };
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let b = two.ask_b("--wait=30000");
    // It has looked by now, and waits for the lock.
    std::thread::sleep(Duration::from_millis(1500));
    set(Some("running"));
    db.execute_batch("COMMIT").unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(two.runs(), 0);
    set(None);
    ended(b, 0);
    assert_eq!(two.runs(), 1);
}

/// The stable release writes the states anew and leaves their proof as it was.
/// After the way back the stored result counts again, without a run.
#[test]
fn states_that_another_version_wrote_do_not_hide_the_stored_result() {
    let two = Trees::two("import test from 'node:test'; test('x',()=>{});");
    let current = "SELECT count(DISTINCT worktree_id) FROM known_states WHERE validity='current'";
    two.r.status(&["--wait=20000", "x.test.mjs"], 0);
    ended(two.ask_b("--wait=20000"), 0);
    two.until(current, 2);
    two.r.run(&["stop"], 0);
    assert!(two.in_b(&["stop"]).status().unwrap().success());
    let db = rusqlite::Connection::open(two.r.root.join(".git/squeal/store.sqlite")).unwrap();
    let other = "UPDATE main.known_states SET observed_at=observed_at+1,validity='stale'";
    assert!(db.execute(other, []).unwrap() > 0);
    drop(db);
    two.r.run(&["start"], 0);
    assert!(two.in_b(&["start"]).status().unwrap().success());
    two.until(current, 2);
    assert_eq!(two.runs(), 1);
}

/// A slow test reads `dep.mjs` through another module, and four quick ones read
/// `only.mjs` so too. They are the first tests of an edit of both, so the slow
/// one is left to catch-up. Its starts are noted, and in the first worktree it
/// ends after `go`.
fn reached() -> Trees {
    let r = Repo::new();
    let write = |name: &str, text: &str| fs::write(r.root.join(name), text).unwrap();
    write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]}],"coverage":{"enabled":false},
            "lint":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"},
            "runner":{"tierSize":4}}"#,
    );
    for name in ["dep", "only"] {
        write(&format!("{name}.mjs"), "export const dep = 0;\n");
        let text = format!("export {{dep}} from './{name}.mjs';\n");
        write(&format!("through-{name}.mjs"), &text);
    }
    for n in 0..4 {
        let text = format!(
            "import test from 'node:test';import {{dep}} from './through-only.mjs';test('{n}',()=>{{dep}});"
        );
        write(&format!("{n}.test.mjs"), &text);
    }
    write(
        "slow.test.mjs",
        r#"import test from 'node:test'; import fs from 'node:fs'; import path from 'node:path';
        import {dep} from './through-dep.mjs';
        test('slow', async () => {
          const here = path.basename(process.cwd());
          await new Promise(resolve => setTimeout(resolve, 600));
          if (!dep) return;
          fs.appendFileSync('../starts', here+'\n');
          for (let i=0; here!=='b' && i<1200 && !fs.existsSync('../go'); i++)
            await new Promise(resolve => setTimeout(resolve, 50));
        });"#,
    );
    let git = |args: &[&str]| assert!(r.cmd("git").args(args).status().unwrap().success());
    git(&["config", "user.name", "T"]);
    git(&["config", "user.email", "t@example.org"]);
    git(&["add", "-A", "."]);
    git(&["commit", "-qm", "files"]);
    let mut roots = vec![r.root.clone()];
    for name in ["b", "c"] {
        git(&["worktree", "add", "-q", "--detach", &format!("../{name}")]);
        roots.push(r.home.join(name));
        fs::create_dir(r.home.join(name).join("node_modules")).unwrap();
    }
    let trees = Trees { r, roots };
    for root in &trees.roots {
        assert!(trees.at(root, &["start"]).status().unwrap().success());
        let all = trees
            .at(root, &["run", "--all", "--wait", "60000"])
            .output();
        assert!(all.unwrap().status.success());
    }
    trees
}

impl Trees {
    fn change(&self, root: &Path) {
        fs::write(root.join("dep.mjs"), "export const dep = 1;\n").unwrap();
    }
    /// What an edit leaves to a batch waits for a quiet time or a commit.
    fn commit(&self, root: &Path) {
        let mut git = self.r.cmd("git");
        let git = git.current_dir(root).args(["commit", "-qam", "change"]);
        assert!(git.status().unwrap().success());
    }
    fn starts(&self) -> String {
        fs::read_to_string(self.r.home.join("starts")).unwrap_or_default()
    }
}

/// 032-1406. A wait that names no test asks for none: what the other worktree
/// runs already is not started here too, whatever run is stored meanwhile.
#[test]
fn a_wait_without_a_name_starts_nothing_that_another_worktree_runs() {
    let two = reached();
    let (a, b) = (&two.roots[0], &two.roots[1]);
    let end = Instant::now() + Duration::from_secs(40);
    two.change(a);
    two.commit(a);
    while two.starts().is_empty() {
        assert!(Instant::now() < end, "the slow test never began");
        std::thread::sleep(Duration::from_millis(30));
    }
    fs::write(b.join("only.mjs"), "export const dep = 2;\n").unwrap();
    two.change(b);
    two.commit(b);
    // All but the slow one have their results, and that one waits for `a`.
    let held = "SELECT count(*) FROM meta WHERE key LIKE 'claim-wait:%' AND value LIKE '1:%'";
    two.until(held, 1);
    two.until(
        "SELECT count(*) FROM test_file_keys WHERE pending='running'",
        1,
    );
    let wait = (two.in_b(&["status", "--json", "--wait=20000"]))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    for n in 0..3 {
        let runs = two.runs();
        let text = format!("import test from 'node:test';test('own',()=>{{}});// {n}");
        fs::write(two.roots[2].join("0.test.mjs"), text).unwrap();
        while two.runs() == runs {
            assert!(Instant::now() < end, "no run was stored");
            std::thread::sleep(Duration::from_millis(30));
        }
        std::thread::sleep(Duration::from_millis(1500));
    }
    assert_eq!(two.starts().lines().count(), 1, "{}", two.starts());
    fs::write(two.r.home.join("go"), "").unwrap();
    let v = ended(wait, 0);
    assert_eq!(v["wait"]["edit"]["pending"], Value::Int(0), "{v}");
    assert_eq!(two.starts().lines().count(), 1, "{}", two.starts());
}
