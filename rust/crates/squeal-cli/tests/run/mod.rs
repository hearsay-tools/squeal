use std::process::Command;

#[test]
fn rejects_conflicting_options_before_daemon_access() {
    let tmp = tempfile::tempdir().unwrap();
    for (args, reason) in [
        (
            &["run", "--slow", "--force"][..],
            "unknown argument \"--force\" with --slow",
        ),
        (&["run", "tests", "--json"], "--json needs --base <ref>"),
        (
            &["retry", "a", "--cancel", "--reason=load"],
            "--cancel takes no --reason",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_squeal"))
            .env_clear()
            .env("HOME", tmp.path())
            .env("TMPDIR", tmp.path())
            .env("XDG_RUNTIME_DIR", tmp.path())
            .current_dir(tmp.path())
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(reason),
            "{output:?}"
        );
    }
}

use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use squeal_json::Value;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    time::{Duration, Instant},
};

struct Repo {
    _temp: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
}
impl Repo {
    fn new() -> Self {
        let temp = tempfile::tempdir_in("/tmp").unwrap();
        let home = temp.path().canonicalize().unwrap();
        fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).unwrap();
        let root = home.join("repo");
        fs::create_dir(&root).unwrap();
        let repo = Self {
            _temp: temp,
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
    fn cmd(&self, name: &str) -> Command {
        let mut cmd = Command::new(name);
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", &self.home)
            .env("TMPDIR", &self.home)
            .env("XDG_RUNTIME_DIR", &self.home)
            .current_dir(&self.root);
        cmd
    }
    fn put(&self, path: &str, data: &str) {
        fs::write(self.root.join(path), data).unwrap();
    }
    fn cli(&self, args: &[&str], code: i32) -> String {
        let out = self
            .cmd(env!("CARGO_BIN_EXE_squeal"))
            .args(args)
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?}: {text} {err}");
        if code == 2 {
            return err;
        }
        assert!(err.is_empty(), "{err}");
        text
    }
    fn json(&self, args: &[&str], code: i32) -> Value {
        let text = self.cli(args, code);
        squeal_json::parse(&text).unwrap()
    }
    fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.root.join(".git/squeal/store.sqlite")).unwrap()
    }
    fn stop(&self) {
        let end = Instant::now() + Duration::from_secs(8);
        if let Ok(layout) = Scratch::open_live_in(&self.root, Some(self.home.clone()))
            && let Ok(owner) = socket::ping(&layout, end)
        {
            let _ = socket::call(&layout, &owner, &Request::Shutdown, end);
        }
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        self.stop();
    }
}
const CONFIG: &str = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","tests":["**/y.test.mjs"],"at":"manual"}],"slow":{"include":["**/z.test.mjs"]},"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#;
const FAIL: &str = "import test from 'node:test'; test('broken',()=>{throw Error('ouch')});";
#[test]
fn group_base_paths_and_failures() {
    let r = Repo::new();
    assert!(
        r.cli(&["run", "missing"], 2)
            .contains("no group \"missing\"")
    );
    assert!(
        r.cli(&["run", "tests", "../outside"], 2)
            .contains("not inside the worktree")
    );
    assert_eq!(
        r.json(&["run", "tests", "--base", "HEAD", "--wait", "--json"], 3)["changedPaths"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert!(!r.root.join(".git/squeal").exists());
    r.put("squeal.config.json", CONFIG);
    r.put("y.test.mjs", FAIL);
    assert!(
        r.cli(&["run", "suite", "y.test.mjs", "--wait=10000"], 1)
            .contains("1 known failure")
    );
    assert!(
        r.cli(&["run", "suite", "x.test.mjs", "--wait"], 3)
            .contains("Group tests has 1 test file")
    );
    let answer = r.json(
        &[
            "run", "suite", "--base", "HEAD", "--json", "--wait", "10000",
        ],
        1,
    );
    assert_eq!(answer["selected"][0]["path"], "y.test.mjs");
    assert_eq!(answer["selected"][0]["verdict"], "failed");
    assert_eq!(answer["selected"][0]["from"], "store");
    assert_eq!(answer["wholeGroup"], Value::Bool(false));
    assert!(r.cli(&["run", "suite"], 0).contains("all are current"));
}
#[test]
fn lanes_and_force_really_dispatch() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    r.put("y.test.mjs", FAIL);
    r.put(
        "z.test.mjs",
        "import test from 'node:test'; test('slow',()=>{});",
    );
    let fast = r.cli(&["run", "--fast", "--wait", "10000"], 0);
    assert!(
        fast.contains("fast lane only") && fast.contains("1 test file,"),
        "{fast}"
    );
    let slow = r.cli(&["run", "--slow", "--wait", "10000"], 0);
    assert!(slow.contains("slow file"), "{slow}");
    let before = || {
        r.db()
            .query_row("SELECT count(*) FROM runs", [], |row| row.get::<_, i64>(0))
            .unwrap()
    };
    let n = before();
    let forced = r.cli(&["run", "--fast", "--force", "--wait"], 0);
    assert!(before() > n, "{forced}");
    assert!(
        r.cli(&["run", "--all", "--wait", "10000"], 1)
            .contains("3 test files")
    );
    assert!(r.cli(&["run", "--all", "--wait=0"], 3).contains("deadline"));
}
#[test]
fn durable_retry_withdrawal_spending_and_live_recovery() {
    let r = Repo::new();
    r.put("x.test.mjs", FAIL);
    r.cli(&["run", "tests", "--wait", "10000"], 1);
    assert!(
        r.cli(&["retry", "x.test.mjs"], 1)
            .contains("needs --reason")
    );
    r.stop();
    let ask = ["retry", "--reason=environment", "x.test.mjs"];
    assert!(r.cli(&ask, 0).contains("No daemon took the request"));
    assert!(r.cli(&ask, 1).contains("already retried"));
    assert!(
        r.cli(&["retry", "--cancel", "x.test.mjs"], 0)
            .contains("1 request")
    );
    r.cli(&["retry", "--cancel", "x.test.mjs"], 1);
    r.cli(&["run", "tests", "--wait", "10000"], 1);
    assert!(r.cli(&ask, 0).starts_with("Retry queued"));
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let raw = r
            .db()
            .query_row("SELECT value FROM meta WHERE key='retries'", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap();
        let rows = squeal_json::parse(&raw).unwrap();
        assert_eq!(rows[0]["end"]["outcome"], "cancelled");
        if rows[1]["end"]["outcome"] == "failed" {
            assert!(rows[1]["end"]["runId"].as_str().is_some());
            break;
        }
        assert!(Instant::now() < end, "{raw}");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(r.cli(&ask, 1).contains("failed again"));
}

#[test]
fn named_lint_respects_changed_paths() {
    let r = Repo::new();
    let package =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/eslint");
    if !package.exists() {
        return;
    }
    std::os::unix::fs::symlink(
        package.canonicalize().unwrap(),
        r.root.join("node_modules/eslint"),
    )
    .unwrap();
    r.put(".gitignore", "node_modules\n");
    r.put("package.json", "{}");
    r.put(
        "eslint.config.mjs",
        "export default [{rules:{'no-debugger':'error'}}];",
    );
    r.put("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"checks":[{"name":"style","lint":true,"at":"manual"}],"lint":{"enabled":true,"tools":["eslint"],"include":["*.js"]},"coverage":{"enabled":false}}"#);
    r.put("bad.js", "debugger;");
    assert!(r.cmd("git").args(["add", "."]).status().unwrap().success());
    assert!(
        r.cmd("git")
            .args([
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.org",
                "commit",
                "-qm",
                "base"
            ])
            .status()
            .unwrap()
            .success()
    );
    r.put("good.js", "export default 1;");
    assert!(
        r.cli(&["run", "style", "good.js"], 2)
            .contains("takes no paths")
    );
    let answer = r.json(
        &[
            "run", "style", "--base", "HEAD", "--wait", "10000", "--json",
        ],
        0,
    );
    assert_eq!(answer["kind"], "lint");
    assert_eq!(
        answer["verdict"]["line"],
        "Group style completed: no lint findings in 1 file"
    );
    assert!(
        r.cli(&["run", "style", "--wait", "10000"], 1)
            .contains("lint findings in 1 of 2 files")
    );
}
#[test]
fn source_closure_selects_just_the_reading_test() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    r.put("source.mjs", "export const n = 1;");
    r.put("x.test.mjs","import test from 'node:test'; import {n} from './source.mjs'; test('value',()=>{if(n!==1)throw Error()});");
    r.put("bad.test.mjs", FAIL);
    let answer = r.cli(&["run", "tests", "source.mjs", "--wait", "10000"], 0);
    assert!(
        answer.contains("these paths select 1 test file"),
        "{answer}"
    );
    r.cli(&["run", "tests", "--wait", "10000"], 1);
    assert!(
        r.cli(&["retry", "x.test.mjs", "--reason", "load"], 1)
            .contains("no known failure")
    );
}
