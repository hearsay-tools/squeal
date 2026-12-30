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

mod failed_runner;
mod ignored_inputs;
mod kept;
mod link_away;
mod linked_outside;
mod lint_verdict;
mod moved_link;
mod nested_absent;
mod nested_manifest;
mod nested_repository;
mod never_saved;
mod newer_revision;
mod no_install;
mod outside_preload;
mod outside_preload_812;
mod owed;
mod owed_selection;
mod repairs;
mod repo;
mod rests;
mod retry_in_time;
mod runs_again;
mod runtime_files;
mod second_worktree;
mod selectors;
mod shared_walks;
mod stopped;
mod unmatched;
mod unresolved;
mod until_start;
use repo::Repo;
use squeal_json::Value;
use std::time::{Duration, Instant};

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
    let ask = r.cli(&["retry", "y.test.mjs", "--reason", "environment"], 0);
    assert!(
        ask.contains("the suite group waits for `squeal run suite`"),
        "{ask}"
    );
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
    assert_eq!(answer["queued"], 1);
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

#[test]
fn commit_group_cuts_reader_tier_per_source() {
    let r = Repo::new();
    r.put(
        "squeal.config.json",
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "checks":[{"name":"ci","runner":"nodeTest","tests":["**/*.test.mjs"],"at":"commit"}],
        "runner":{"tierSize":1},"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}
    }"#,
    );
    r.put("source.mjs", "export const value = true;");
    for name in ["source", "a", "x"] {
        r.put(
            &format!("{name}.test.mjs"),
            "import './source.mjs'; import test from 'node:test'; test('ok',()=>{});",
        );
    }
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
    r.put("source.mjs", "export const value = false;");
    let answer = r.json(
        &["run", "ci", "--base", "HEAD", "--json", "--wait", "10000"],
        0,
    );
    assert_eq!(answer["omitted"], 1, "{answer:?}");
    let files = answer["selected"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert!(files.iter().any(|f| f["path"] == "source.test.mjs"));
}

#[test]
fn no_result_runs_once_without_spending_a_failure_retry() {
    let r = Repo::new();
    r.put("squeal.config.json", CONFIG);
    r.put("y.test.mjs", FAIL);
    r.cli(&["run", "--fast", "--wait", "10000"], 0);
    r.stop();
    let ask = r.cli(&["retry", "y.test.mjs"], 0);
    assert!(ask.contains("spends no retry"), "{ask}");
    assert!(
        r.cli(&["retry", "y.test.mjs"], 0)
            .contains("already, pending")
    );
    let db = r.db();
    let raw: String = db
        .query_row("SELECT value FROM meta WHERE key='retries'", [], |r| {
            r.get(0)
        })
        .unwrap();
    let records = squeal_json::parse(&raw).unwrap();
    assert_eq!(records.as_array().unwrap().len(), 1);
    assert_eq!(records[0]["noResult"].as_bool(), Some(true));
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    r.cli(&["retry", "--cancel", "y.test.mjs"], 0);
    r.put("new.test.mjs", FAIL);
    let answer = r.cli(&["retry", "new.test.mjs", "not-found"], 1);
    assert!(answer.contains("not-found does not exist"));
}
