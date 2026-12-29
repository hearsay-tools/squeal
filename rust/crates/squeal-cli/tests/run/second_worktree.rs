//! 032-1024. Two worktrees are open, and neither lists again: a request in one
//! still takes what the other has passed meanwhile, as the TypeScript CLI does.
use super::{Repo, repairs::until};
use squeal_json::{Value, object};
use squeal_store::repos::TestFileRef;
use std::{
    fs,
    path::{Path, PathBuf},
};

const TESTS: usize = 3;

struct Two {
    r: Repo,
    b: PathBuf,
}
impl Two {
    fn new(vitest: bool) -> Self {
        let r = Repo::new();
        if vitest {
            r.only_vitest("globals:false", "");
        } else {
            fs::remove_file(r.root.join("x.test.mjs")).unwrap();
            r.put(".gitignore", "node_modules/\n");
        }
        for n in 1..=TESTS {
            let test = if vitest {
                format!(
                    "import {{test}} from 'vitest';import {{v}} from './m{n}.mjs';test('t',()=>{{if(!v)throw Error('red')}});"
                )
            } else {
                format!(
                    "import test from 'node:test';import {{v}} from './m{n}.mjs';test('t',()=>{{if(!v)throw Error('red')}});"
                )
            };
            r.put(&format!("t{n}.test.mjs"), &test);
            r.put(&format!("m{n}.mjs"), "export const v=1;");
        }
        let two = Self {
            b: r.root.with_file_name("b"),
            r,
        };
        let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
        two.git(&["add", "-A"]);
        two.git(&[&user[..], &["commit", "-qm", "tests"]].concat());
        two.git(&["worktree", "add", "-q", "--detach", "../b"]);
        let modules = two.b.join("node_modules");
        fs::create_dir_all(&modules).unwrap();
        if vitest {
            for name in ["vitest", "@vitest"] {
                let real = fs::canonicalize(two.r.root.join("node_modules").join(name)).unwrap();
                std::os::unix::fs::symlink(real, modules.join(name)).unwrap();
            }
        }
        two
    }
    fn git(&self, args: &[&str]) {
        assert!(self.r.cmd("git").args(args).status().unwrap().success());
    }
    fn cli(&self, at: &Path, args: &[&str]) -> (Option<i32>, String) {
        let mut cmd = self.r.cmd(env!("CARGO_BIN_EXE_squeal"));
        let out = cmd.current_dir(at).args(args).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
        (out.status.code(), text.into_owned())
    }
    /// Both have listed their tests, and no test has run.
    fn listed(self) -> Self {
        for at in [&self.r.root, &self.b] {
            assert_eq!(self.cli(at, &["start"]).0, Some(0));
            until(|| {
                let (_, text) = self.cli(at, &["status", "--wait", "1000"]);
                text.contains(&format!("{TESTS} unknown"))
            });
        }
        assert_eq!((self.ran(&self.r.root), self.ran(&self.b)), (0, 0));
        self
    }
    /// How many test files the worktree has run.
    fn ran(&self, at: &Path) -> i64 {
        let root = at.canonicalize().unwrap();
        let id = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
        let sql =
            "SELECT coalesce(sum(json_array_length(test_files)),0) FROM runs WHERE worktree_id=?";
        self.r.db().query_row(sql, [id], |row| row.get(0)).unwrap()
    }
    #[track_caller]
    fn run(&self, at: &Path, args: &[&str], code: i32, ran: i64) -> String {
        let before = self.ran(at);
        let args = [&["run"], args, &["--wait", "30000"]].concat();
        let (exit, text) = self.cli(at, &args);
        assert_eq!(exit, Some(code), "{args:?}: {text}");
        assert_eq!(self.ran(at) - before, ran, "{args:?}: {text}");
        if args[1].starts_with("--") {
            let now = format!("{} already current, {ran} run now", TESTS as i64 - ran);
            assert!(text.contains(&now), "{text}");
        }
        text
    }
    /// A retry of the first test asked in the worktree `asked`, as an older
    /// daemon beside this one can leave it.
    fn put_retry(&self, asked: &str, claim: Value, end: Value) {
        let (project, key): (String, String) = (self.r.db())
            .query_row(
                "SELECT project,key FROM test_file_keys WHERE worktree_id=? AND path='t1.test.mjs'",
                [asked],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        let row = object! {
            "id"=>"x","testFile"=>TestFileRef::new(project, "t1.test.mjs").json(),"key"=>key,
            "session"=>"","reason"=>"environment","askedAt"=>1,"askedIn"=>asked,
            "claim"=>claim,"end"=>end
        };
        let rows = squeal_json::to_string(&Value::Array(vec![row]));
        let db = rusqlite::Connection::open(self.r.root.join(".git/squeal/store.sqlite")).unwrap();
        db.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
        db.execute("INSERT INTO meta(key,value) VALUES('retries',?)", [&rows])
            .unwrap();
    }
    fn id(at: &Path) -> String {
        squeal_store::layout::worktree_id_of_real_path(at.canonicalize().unwrap().to_str().unwrap())
    }
    fn first_passes(&self) {
        self.run(&self.r.root, &["--all"], 0, TESTS as i64);
    }
}

#[test]
fn a_warmup_forces_only_its_worktree_even_after_an_inherited_pass() {
    let two = Two::new(false).listed();
    two.first_passes();
    two.run(&two.b, &["--all"], 0, 0);
    let (exit, text) = two.cli(&two.b, &["warmup"]);
    assert_eq!(exit, Some(0), "{text}");
    assert_eq!(two.ran(&two.b), TESTS as i64);
    assert_eq!(two.ran(&two.r.root), TESTS as i64);
    let record = |at: &Path| -> Option<String> {
        let key = format!("ignored-reads:{}", Two::id(at));
        two.r
            .db()
            .query_row("SELECT (SELECT value FROM meta WHERE key=?)", [key], |r| {
                r.get(0)
            })
            .unwrap()
    };
    assert_eq!(record(&two.r.root), None);
    let warm = record(&two.b).unwrap();
    two.run(&two.b, &["--all", "--force"], 0, TESTS as i64);
    assert_eq!(record(&two.b), Some(warm));
}

#[test]
fn a_request_takes_what_another_open_worktree_has_passed() {
    let two = Two::new(false).listed();
    two.first_passes();
    let text = two.run(&two.b, &["tests", "t1.test.mjs"], 0, 0);
    assert!(text.contains("0 queued by this request"), "{text}");
    two.run(&two.b, &["--fast"], 0, 0);
    two.run(&two.b, &["--all"], 0, 0);
    // Asked for by force it runs here.
    two.run(&two.b, &["--all", "--force"], 0, TESTS as i64);
}

#[test]
fn a_group_takes_what_another_open_worktree_has_passed() {
    let two = Two::new(false).listed();
    two.first_passes();
    two.run(&two.b, &["tests"], 0, 0);
}

#[test]
#[ignore = "requires pnpm install"]
fn vitest_takes_what_another_open_worktree_has_passed() {
    let two = Two::new(true).listed();
    two.first_passes();
    two.run(&two.b, &["--all"], 0, 0);
}

#[test]
fn a_forced_request_and_a_retry_take_nothing() {
    let two = Two::new(false).listed();
    two.first_passes();
    two.run(&two.b, &["--all", "--force"], 0, TESTS as i64);
    // A pass that is here has no retry. So the second worktree has a failure of
    // its own first, and then the first one passes at the same keys.
    let two = Two::new(false);
    let flag = two.r.root.with_file_name("red");
    let test = format!(
        "import test from 'node:test';import fs from 'node:fs';test('t',()=>{{if(fs.existsSync({flag:?}))throw Error('red')}});"
    );
    for at in [&two.r.root, &two.b] {
        fs::write(at.join("t1.test.mjs"), &test).unwrap();
    }
    let two = two.listed();
    fs::write(&flag, "").unwrap();
    let (code, text) = two.cli(&two.b, &["run", "--all", "--wait", "30000"]);
    assert_eq!(code, Some(1), "{text}");
    // A new failure runs once more by itself (032-904).
    until(|| two.ran(&two.b) == TESTS as i64 + 1);
    fs::remove_file(&flag).unwrap();
    // It can have run that failure too by now.
    let args = ["run", "--all", "--force", "--wait", "30000"];
    let (code, text) = two.cli(&two.r.root, &args);
    assert_eq!(code, Some(0), "{text}");
    let before = two.ran(&two.b);
    let (code, text) = two.cli(&two.b, &["retry", "t1.test.mjs", "--reason", "environment"]);
    assert_eq!(code, Some(0), "{text}");
    until(|| two.ran(&two.b) == before + 1);
}

/// The verdict is of the files that this worktree has on disk. The background can
/// run an edited file before the request asks for it, and a new failure runs once
/// more by itself (032-904). So it is about which files ran, not how often.
#[test]
fn a_file_that_differs_here_runs_here() {
    let two = Two::new(false).listed();
    two.first_passes();
    let ran = || -> Vec<String> {
        let sql = "SELECT DISTINCT f.value->>'path' FROM runs, json_each(test_files) f
                   WHERE worktree_id=? ORDER BY 1";
        let db = two.r.db();
        let mut q = db.prepare(sql).unwrap();
        let rows = q.query_map([Two::id(&two.b)], |r| r.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    for (module, code, files) in [
        (("m1.mjs", "export const v=2;"), 0, &["t1.test.mjs"][..]),
        (
            ("m2.mjs", "export const v=0;"),
            1,
            &["t1.test.mjs", "t2.test.mjs"],
        ),
    ] {
        fs::write(two.b.join(module.0), module.1).unwrap();
        let (exit, text) = two.cli(&two.b, &["run", "--all", "--wait", "30000"]);
        assert_eq!(exit, Some(code), "{text}");
        assert_eq!(ran(), files, "{text}");
    }
}

/// The human ruled on 2026-10-09 (001-170).
#[test]
fn another_worktrees_failure_runs_here() {
    let two = Two::new(false);
    for at in [&two.r.root, &two.b] {
        fs::write(at.join("m1.mjs"), "export const v=0;").unwrap();
    }
    let two = two.listed();
    let (code, text) = two.cli(&two.r.root, &["run", "--all", "--wait", "30000"]);
    assert_eq!(code, Some(1), "{text}");
    let (code, text) = two.cli(&two.b, &["run", "--all", "--wait", "30000"]);
    assert_eq!(code, Some(1), "{text}");
    // The background can have run it before the request asks for it (032-1085).
    let ways = [
        "2 already current, 1 run now",
        "3 already current, 0 run now",
    ];
    assert!(ways.iter().any(|w| text.contains(w)), "{text}");
    // A new failure may be looked at once more. The passes are not run.
    assert!((1..=2).contains(&two.ran(&two.b)), "{text}");
}

/// The first one goes on to a state that fails. Its pass of the files as they
/// are here stays proven, and its failure is of other files.
#[test]
fn a_pass_counts_after_the_other_worktree_has_moved_on() {
    let two = Two::new(false).listed();
    two.first_passes();
    fs::write(two.r.root.join("m1.mjs"), "export const v=0;").unwrap();
    let (code, text) = two.cli(&two.r.root, &["run", "--all", "--wait", "30000"]);
    assert_eq!(code, Some(1), "{text}");
    two.run(&two.b, &["--all"], 0, 0);
}

/// Both at once: each file is run or taken over, and the verdict stands.
#[test]
fn the_other_worktree_changes_while_this_one_asks() {
    let two = Two::new(false).listed();
    two.first_passes();
    std::thread::scope(|s| {
        s.spawn(|| {
            for v in [0, 2, 0] {
                fs::write(two.r.root.join("m1.mjs"), format!("export const v={v};")).unwrap();
                two.cli(&two.r.root, &["run", "--all", "--wait", "30000"]);
            }
        });
        let (code, text) = two.cli(&two.b, &["run", "--all", "--wait", "30000"]);
        assert_eq!(code, Some(0), "{text}");
    });
    let (code, text) = two.cli(&two.b, &["run", "--all", "--wait", "30000"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("3 already current, 0 run now"), "{text}");
}

/// Both have run all tests, and each has its own failure of the first one. Its
/// cause, outside the worktrees, is gone now.
fn both_failed() -> Two {
    let two = Two::new(false);
    let module = "import fs from 'node:fs';export const v=fs.existsSync('../gone');";
    for at in [&two.r.root, &two.b] {
        fs::write(at.join("m1.mjs"), module).unwrap();
    }
    let two = two.listed();
    for at in [&two.r.root, &two.b] {
        let (code, text) = two.cli(at, &["run", "--all", "--wait", "30000"]);
        assert_eq!(code, Some(1), "{text}");
    }
    fs::write(two.b.with_file_name("gone"), "").unwrap();
    two
}

/// A verdict of one clears no failure of the other. Each open worktree reads the
/// shared list of retries, and the other one was first here.
#[test]
fn a_retry_runs_where_it_was_asked() {
    let two = both_failed();
    let [a, b] = [&two.r.root, &two.b].map(|at| Two::id(at));
    let before = (two.ran(&two.r.root), two.ran(&two.b));
    let claim = object! {"worktreeId"=>a,"at"=>1};
    two.put_retry(&b, claim, Value::Null);
    until(|| two.cli(&two.b, &["status", "t1.test.mjs"]).0 == Some(0));
    let ran = (two.ran(&two.r.root), two.ran(&two.b));
    assert_eq!((ran.0 - before.0, ran.1 - before.1), (0, 1));
}

#[test]
fn a_retry_in_one_worktree_spends_none_of_the_other() {
    let two = both_failed();
    for at in [&two.r.root, &two.b] {
        let (code, text) = two.cli(at, &["retry", "t1.test.mjs", "--reason", "environment"]);
        assert_eq!(code, Some(0), "{text}");
        until(|| two.cli(at, &["status", "t1.test.mjs"]).0 == Some(0));
    }
}

/// An older daemon can have run it in the other worktree. That says nothing here.
#[test]
fn a_retry_that_another_worktree_ended_is_not_spent() {
    let two = both_failed();
    let [a, b] = [&two.r.root, &two.b].map(|at| Two::id(at));
    let end = object! {"outcome"=>"passed","at"=>2,"worktreeId"=>a,"runId"=>"r"};
    two.put_retry(&b, Value::Null, end);
    let (code, text) = two.cli(&two.b, &["retry", "t1.test.mjs", "--reason", "environment"]);
    assert_eq!(code, Some(0), "{text}");
    until(|| two.cli(&two.b, &["status", "t1.test.mjs"]).0 == Some(0));
}

/// Nobody is left where it was asked, so the open one at that key runs it.
#[test]
fn a_retry_of_a_closed_worktree_ends_in_the_open_one() {
    let two = both_failed();
    assert_eq!(two.cli(&two.b, &["stop"]).0, Some(0));
    let (code, text) = two.cli(&two.b, &["retry", "t1.test.mjs", "--reason", "environment"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("No daemon took the request now"), "{text}");
    until(|| two.cli(&two.r.root, &["status", "t1.test.mjs"]).0 == Some(0));
}

/// 032-1085. It rests a minute after its last work, and lists again only when
/// someone asks, and only because the other one has stored something since.
#[test]
fn a_status_brings_what_was_stored_while_this_one_rests() {
    use squeal_daemon::{scratch::Scratch, socket};
    use std::time::{Duration, Instant};
    let two = Two::new(false);
    for at in [&two.r.root, &two.b] {
        let config = at.join("squeal.config.json");
        let text = fs::read_to_string(&config).unwrap();
        let text = text.replacen('{', r#"{"runner":{"hostIdleMinutes":1},"#, 1);
        fs::write(config, text).unwrap();
    }
    let two = two.listed();
    let seen = |name: &str| {
        let end = Instant::now() + Duration::from_secs(8);
        let layout =
            Scratch::open_live_in(&two.r.root, two.r.root.parent().map(Path::to_path_buf)).unwrap();
        let owner = socket::ping(&layout, end).unwrap();
        let stats = socket::call(&layout, &owner, &socket::Request::Stats, end);
        let stats = stats.unwrap().unwrap();
        let id = Two::id(&two.b);
        let mut roots = stats["roots"].as_array().unwrap().iter();
        let here = roots.find(|r| r["worktree"].as_str() == Some(&id));
        here.unwrap()["observation"][name].as_bool() == Some(true)
    };
    let within = |name: &str, seconds| {
        let end = Instant::now() + Duration::from_secs(seconds);
        while !seen(name) {
            assert!(Instant::now() < end, "never {name}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    // What a test reads is new to the clone once, and ends each rest. So it is
    // told first, by runs of another content.
    let edit = |more: &str| {
        for n in 1..=TESTS {
            let file = format!("t{n}.test.mjs");
            let text = fs::read_to_string(two.b.join(&file)).unwrap();
            two.r.put(&file, &format!("{text}{more}"));
        }
        let (code, text) = two.cli(&two.r.root, &["run", "--all", "--wait", "30000"]);
        assert_eq!(code, Some(0), "{text}");
    };
    edit("// other");
    within("quiet", 100);
    let (_, text) = two.cli(&two.b, &["status"]);
    assert!(!text.contains(&format!("all {TESTS} test files")), "{text}");
    assert!(seen("quiet") && !seen("missed"), "{text}");
    edit("");
    within("missed", 12);
    assert!(seen("quiet"));
    let (code, text) = two.cli(&two.b, &["status"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains(&format!("all {TESTS} test files")), "{text}");
    assert_eq!(two.ran(&two.b), 0);
}
