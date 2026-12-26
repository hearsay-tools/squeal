//! 032-366: changes made while Squeal was stopped (decision 16784; 011 C4 as
//! amended 2026-12-21, 032 D15; `research/beta-5-r6-stop.md`). Shipping CLI
//! and daemon, default `lookup-only`, a healthy SessionStart (no late Ready).
//! After an ordinary `squeal stop`, an edit is proven against the worktree's
//! saved snapshot when a hook restarts the daemon: the edited test runs, its
//! failure is stored and told once. An unrelated never-run test stays a
//! lookup-only miss. Only hooks follow the stop: no named wait, retry or run.
//!
//! Controls: a first scan with no saved snapshot is a baseline, not an edit;
//! `stop --until-start` holds through the edit; `lookup-then-run-missing`
//! runs the misses the default leaves idle.
//!
//! Run on Linux, from `rust/`:
//! `cargo test --locked -p squeal-cli --test cli -- daemon::restart --nocapture`
mod advice;
mod bind;
#[cfg(target_os = "linux")]
mod handover;
#[cfg(target_os = "linux")]
mod idle_end;
#[cfg(target_os = "linux")]
mod lifetime;
mod notice;
#[cfg(target_os = "linux")]
mod taken_over;
mod terminals;
#[cfg(target_os = "linux")]
mod waiter;

use super::{Repo, seed};
use rusqlite::Connection;
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Request},
};
use squeal_json::{Value, object, parse, to_string};
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    fs,
    io::Write,
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

const FAILING: &str =
    "import test from 'node:test'; test('edit',()=>{throw Error('intentional')});";
const PASSING: &str = "import test from 'node:test'; test('pass again',()=>{});";

fn claude_payload(event: &str, extra: Value) -> String {
    let mut payload = object! {
        "cwd" => ".",
        "session_id" => "s366",
        "hook_event_name" => event,
        "source" => "startup", "prompt" => "edit x"
    };
    if let (Value::Object(p), Value::Object(e)) = (&mut payload, extra) {
        for (k, v) in e.iter() {
            p.insert(k.clone(), v.clone());
        }
    }
    to_string(&payload)
}

/// One Claude Code hook through the shipping CLI, as an interactive session.
fn claude(repo: &Repo, name: &str, event: &str, extra: Value) -> Output {
    let payload = claude_payload(event, extra);
    let mut child = repo
        .cli()
        .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
        .args(["hook", "claude-code", name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(payload.as_bytes()).unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{name}: {output:?}");
    output
}

fn text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// A test's repository. Dropping it runs `squeal stop` on each root, shuts
/// down a daemon serving none of them, and waits for the daemon's lifetime
/// lock, so no exiting daemon writes into the runtime directory after `Repo`
/// removes it.
struct Fixture {
    repo: Repo,
    roots: std::cell::RefCell<Vec<std::path::PathBuf>>,
}

impl std::ops::Deref for Fixture {
    type Target = Repo;
    fn deref(&self) -> &Repo {
        &self.repo
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        for root in self.roots.borrow().iter().rev() {
            let _ = self.repo.cli().arg("stop").arg(root).output();
        }
        self.repo.shutdown();
        let lock = self.repo.root.join(".git/squeal/daemon-lifetime.lock");
        let by = Instant::now() + Duration::from_secs(10);
        while let Ok(file) = fs::File::open(&lock)
            && file.try_lock().is_err()
            && Instant::now() < by
        {
            thread::sleep(Duration::from_millis(20));
        }
    }
}

/// `seed`'s repository plus an unrelated test and the chosen start policy.
fn repo(on_start: Option<&str>, x: &str) -> Fixture {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let path = repo.root.join("squeal.config.json");
    if let Some(policy) = on_start {
        let Value::Object(mut config) = parse(&fs::read_to_string(&path).unwrap()).unwrap() else {
            unreachable!()
        };
        config.insert("baseline", object! {"onStart" => policy});
        fs::write(&path, to_string(&Value::Object(config))).unwrap();
    }
    fs::write(
        repo.root.join("y.test.mjs"),
        "import test from 'node:test'; test('unrelated',()=>{});",
    )
    .unwrap();
    fs::write(repo.root.join("x.test.mjs"), x).unwrap();
    git(&repo, &["add", "."]);
    git(
        &repo,
        &[
            "-c",
            "user.name=T",
            "-c",
            "user.email=t@example.org",
            "commit",
            "-qm",
            "two",
        ],
    );
    Fixture {
        roots: vec![repo.root.clone()].into(),
        repo,
    }
}

fn git(repo: &Repo, args: &[&str]) {
    let ok = Command::new("git")
        .env_clear()
        .env("HOME", &repo.runtime)
        .current_dir(&repo.root)
        .args(args)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

fn db(repo: &Repo) -> Connection {
    Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap()
}

fn worktree(repo: &Repo) -> String {
    worktree_id_of_real_path(repo.root.to_str().unwrap())
}

/// Stored results of one test file: (check, kind, outcome, revision).
fn results(repo: &Repo, file: &str) -> Vec<(String, String, String, i64)> {
    let db = db(repo);
    let mut q = db
        .prepare(
            "SELECT c.full_name, c.kind, r.outcome, r.revision FROM results r
             JOIN checks c ON c.id=r.check_id
             WHERE c.test_path=?1 AND r.worktree_id=?2 ORDER BY r.recorded_at, r.rowid",
        )
        .unwrap();
    q.query_map([file, &worktree(repo)], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
    })
    .unwrap()
    .map(Result::unwrap)
    .collect()
}

/// Runs whose files named this test file, after any of them ended.
fn runs(repo: &Repo, file: &str) -> Vec<(i64, Option<String>)> {
    let db = db(repo);
    let mut q = db
        .prepare(
            "SELECT revision, end_state FROM runs WHERE worktree_id=?1
             AND instr(test_files, ?2) ORDER BY started_at",
        )
        .unwrap();
    q.query_map([&worktree(repo), file], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// The saved snapshot row of `x.test.mjs` (the ledger a restart compares against).
fn snapshot(repo: &Repo) -> Option<String> {
    db(repo)
        .query_row(
            "SELECT hash FROM file_hashes WHERE worktree_id=?1 AND path='x.test.mjs'",
            [worktree(repo)],
            |r| r.get(0),
        )
        .ok()
}

/// Numbered revisions: (trigger, changes JSON).
fn revisions(repo: &Repo) -> Vec<(String, String)> {
    let db = db(repo);
    let mut q = db
        .prepare("SELECT trigger, changes FROM revisions WHERE worktree_id=?1 ORDER BY number")
        .unwrap();
    q.query_map([worktree(repo)], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn until(what: &str, repo: &Repo, mut done: impl FnMut() -> bool) {
    let by = Instant::now() + Duration::from_secs(60);
    while !done() {
        assert!(
            Instant::now() < by,
            "{what}: runs {:?}, results x {:?} y {:?}, revisions {:?}",
            runs(repo, ".test.mjs"),
            results(repo, "x.test.mjs"),
            results(repo, "y.test.mjs"),
            revisions(repo)
        );
        thread::sleep(Duration::from_millis(50));
    }
}

fn serving(repo: &Repo) -> bool {
    Scratch::open_live_in(&repo.root, Some(repo.runtime.clone()))
        .is_ok_and(|layout| socket::ping(&layout, Instant::now() + Duration::from_secs(1)).is_ok())
}

/// Whether a live daemon has this worktree's root registered.
fn registered(repo: &Repo) -> bool {
    let Ok(layout) = Scratch::open_live_in(&repo.root, Some(repo.runtime.clone())) else {
        return false;
    };
    let Ok(owner) = socket::ping(&layout, Instant::now() + Duration::from_secs(1)) else {
        return false;
    };
    let id = worktree(repo);
    let stats = super::call(&layout, &owner, Request::Stats);
    stats["roots"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["worktree"].as_str() == Some(&id))
}

/// A SessionStart that says Ready, the root registered. On a slow host the
/// hook may run out of its 1.8 s and then says nothing: ask again.
fn register(repo: &Repo) {
    let by = Instant::now() + Duration::from_secs(60);
    let out = loop {
        let out = claude(repo, "session-start", "SessionStart", object! {});
        if !out.stdout.is_empty() || !out.status.success() || Instant::now() > by {
            break out;
        }
    };
    assert!(
        text(&out).contains("SQUEAL · registered at revision"),
        "{out:?}"
    );
    assert!(registered(repo));
}

fn stop(repo: &Repo, args: &[&str]) {
    let out = repo.cli().arg("stop").args(args).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(text(&out).contains("Squeal daemon stopped"), "{out:?}");
    assert!(!serving(repo));
    let daemon = &status(repo)["daemon"];
    assert_eq!(daemon["stopped"].as_bool(), Some(true), "{daemon:?}");
    let held = daemon["untilStart"].as_bool() == Some(true);
    assert_eq!(held, args.contains(&"--until-start"), "{daemon:?}");
}

/// The agent's edit after the stop: prompt, PreToolUse(Edit), the write.
fn edit(repo: &Repo, body: &str) {
    claude(repo, "user-prompt-submit", "UserPromptSubmit", object! {});
    let file = repo.root.join("x.test.mjs");
    let pre = object! {
        "tool_name" => "Edit",
        "tool_input" => object! {"file_path" => file.to_str().unwrap()}
    };
    let out = claude(repo, "pre-tool-use", "PreToolUse", pre);
    assert!(out.stdout.is_empty(), "{out:?}");
    fs::write(file, body).unwrap();
}

/// The `squeal status --json` pull, never a wait.
fn status(repo: &Repo) -> Value {
    let out = repo.cli().args(["status", "--json"]).output().unwrap();
    parse(&String::from_utf8_lossy(&out.stdout)).unwrap_or_else(|_| panic!("{out:?}"))
}

/// Hook outputs that told the failure: PostToolBatch until it is told and
/// three more after it, then Stop. Gives up at `limit` when it is never told.
fn told(repo: &Repo, limit: Duration) -> Vec<String> {
    let batch = object! {"tool_calls" => vec![object! {"tool_name" => "Edit"}]};
    let by = Instant::now() + limit;
    let mut told = vec![];
    let mut after = None;
    for n in 0.. {
        let out = claude(repo, "post-tool-batch", "PostToolBatch", batch.clone());
        if text(&out).contains("intentional") {
            told.push(format!("batch {n}: {}", text(&out)));
            after.get_or_insert(n + 3);
        }
        if after.is_some_and(|last| n >= last) || (after.is_none() && Instant::now() > by) {
            break;
        }
        thread::sleep(Duration::from_millis(200));
    }
    let out = claude(repo, "stop", "Stop", object! {"stop_hook_active" => false});
    if text(&out).contains("intentional") {
        told.push(format!("stop: {}", text(&out)));
    }
    told
}

fn evidence(repo: &Repo, told: &[String]) -> String {
    format!(
        "runs {:?}, x {:?}, y {:?}, revisions {:?}, told {told:#?}",
        runs(repo, ".test.mjs"),
        results(repo, "x.test.mjs"),
        results(repo, "y.test.mjs"),
        revisions(repo)
    )
}

/// The restart after an ordinary stop proves the edit and runs it once.
fn expect_edit_ran_once(repo: &Repo) {
    let told = told(repo, Duration::from_secs(30));
    let context = evidence(repo, &told);
    eprintln!("366 evidence: {context}");
    assert!(registered(repo), "a hook restarted the daemon: {context}");
    assert_eq!(told.len(), 1, "{context}");
    let x = results(repo, "x.test.mjs");
    assert_eq!(x.iter().filter(|r| r.2 == "fail").count(), 1, "{context}");
    // The startup revision proved the edit against the saved snapshot.
    let start = revisions(repo);
    assert!(
        start
            .iter()
            .any(|(t, c)| t == "start" && c.contains("x.test.mjs") && !c.contains("y.test.mjs")),
        "{context}"
    );
}

fn saved(repo: &Repo) -> String {
    until("saved snapshot", repo, || snapshot(repo).is_some());
    snapshot(repo).unwrap()
}

/// The agent's edit while the daemon serves: hooks only, until its result.
fn live_edit(repo: &Repo, body: &str, done: impl Fn(&Repo) -> bool) {
    edit(repo, body);
    let batch = object! {"tool_calls" => vec![object! {"tool_name" => "Edit"}]};
    until("live edit", repo, || {
        claude(repo, "post-tool-batch", "PostToolBatch", batch.clone());
        done(repo)
    });
}

fn passed(file: &'static str, name: &'static str) -> impl Fn(&Repo) -> bool {
    move |repo| {
        results(repo, file)
            .iter()
            .any(|r| r.0 == name && r.2 == "pass")
    }
}

const ORIGINAL: &str = "import test from 'node:test'; test('pass',()=>{});";

/// Zero results anywhere: the first scan ran nothing (lookup-only).
#[test]
fn an_edit_while_stopped_with_no_results_runs_and_is_told_once() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    let before = saved(&repo);
    assert!(runs(&repo, ".test.mjs").is_empty());
    assert!(results(&repo, "x.test.mjs").is_empty());
    stop(&repo, &[]);
    edit(&repo, FAILING);
    expect_edit_ran_once(&repo);
    assert_ne!(
        snapshot(&repo).unwrap(),
        before,
        "the snapshot follows the edit"
    );
    // The unrelated miss stays a lookup-only miss: never run, nothing queued.
    let status = status(&repo);
    eprintln!("366 status: {}", to_string(&status));
    assert!(runs(&repo, "y.test.mjs").is_empty());
    assert!(results(&repo, "y.test.mjs").is_empty());
}

/// A prior pass of the same file, from an edit the daemon served.
#[test]
fn an_edit_while_stopped_after_a_pass_runs_and_is_told_once() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    live_edit(&repo, PASSING, passed("x.test.mjs", "pass again"));
    let ran = runs(&repo, "x.test.mjs");
    assert_eq!(ran.len(), 1, "{ran:?}");
    stop(&repo, &[]);
    edit(&repo, FAILING);
    expect_edit_ran_once(&repo);
    // The edit, and the second look at its new failure (032-904).
    until("the second look", &repo, || {
        runs(&repo, "x.test.mjs").len() >= 3
    });
    assert_eq!(runs(&repo, "x.test.mjs").len(), 3);
    assert!(runs(&repo, "y.test.mjs").is_empty());
    assert!(results(&repo, "y.test.mjs").is_empty());
}

/// Negative: no saved snapshot, so the failing file is a baseline miss.
#[test]
fn a_first_scan_is_a_baseline_not_an_edit() {
    let repo = repo(None, FAILING);
    register(&repo);
    saved(&repo);
    let told = told(&repo, Duration::from_secs(8));
    let context = evidence(&repo, &told);
    eprintln!(
        "366 first scan: {context}; status {}",
        to_string(&status(&repo))
    );
    assert!(told.is_empty(), "{context}");
    assert!(runs(&repo, ".test.mjs").is_empty(), "{context}");
}

/// The same first scan runs its misses under `lookup-then-run-missing`.
#[test]
fn a_first_scan_runs_misses_when_the_policy_asks() {
    let repo = repo(Some("lookup-then-run-missing"), FAILING);
    register(&repo);
    let told = told(&repo, Duration::from_secs(30));
    let context = evidence(&repo, &told);
    eprintln!("366 first scan, run missing: {context}");
    assert_eq!(told.len(), 1, "{context}");
    assert_eq!(runs(&repo, "y.test.mjs").len(), 1, "{context}");
}

/// Negative: `stop --until-start` holds through the edit and its hooks.
#[test]
fn stop_until_start_holds_through_the_edit() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    stop(&repo, &["--until-start"]);
    let revisions_before = revisions(&repo);
    edit(&repo, FAILING);
    let told = told(&repo, Duration::from_secs(8));
    let context = evidence(&repo, &told);
    eprintln!("366 until-start: {context}");
    assert!(told.is_empty(), "{context}");
    // At c6b3c14175 a hook still starts a clone daemon here, with no root
    // (reported to the parent for 032-366); the worktree itself stays down.
    assert!(!registered(&repo), "{context}");
    let daemon = &status(&repo)["daemon"];
    assert_eq!(daemon["state"].as_str(), Some("down"), "{daemon:?}");
    assert_eq!(daemon["untilStart"].as_bool(), Some(true), "{daemon:?}");
    assert!(runs(&repo, ".test.mjs").is_empty(), "{context}");
    assert_eq!(revisions(&repo), revisions_before, "{context}");
}

/// Positive: under `lookup-then-run-missing` both files ran at the first
/// scan; the restart runs only the edited one, once.
#[test]
fn an_edit_while_stopped_under_run_missing_runs_and_is_told_once() {
    let repo = repo(Some("lookup-then-run-missing"), ORIGINAL);
    register(&repo);
    saved(&repo);
    until("first scan's runs", &repo, || {
        passed("x.test.mjs", "pass")(&repo) && passed("y.test.mjs", "unrelated")(&repo)
    });
    let y = runs(&repo, "y.test.mjs");
    stop(&repo, &[]);
    edit(&repo, FAILING);
    expect_edit_ran_once(&repo);
    assert_eq!(runs(&repo, "y.test.mjs"), y);
}
