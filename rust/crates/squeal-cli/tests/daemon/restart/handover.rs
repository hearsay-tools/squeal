//! 032-394 (011 C4 as amended for 011-33, C9; 032 D3/D15, decision 16784):
//! keyed validation a stop interrupts is handed to the next explicit start.
//! 0.1.812 records the unfinished file `queued` at its key and its next
//! daemon queues it under any policy unless the lookup hits there
//! (`releaseRunning`, `handover`; `research/beta-5-r6-idle-wake.md`).
//!
//! Shipping CLI and daemon, default `lookup-only`, hooks before the stop,
//! then only `squeal start`: no waiter, named wait, retry or run. The
//! unrelated never-run `y.test.mjs` is a dormant miss and stays idle.
//!
//! Run on Linux, from `rust/`, with a canonical `SQUEAL_NODE`:
//! `cargo test --locked -p squeal-cli --test cli -- daemon::restart::handover --nocapture`
use super::{
    ORIGINAL, Repo, claude, db, edit, register, repo, results, revisions, runs, saved, status,
    stop, until, worktree,
};
use rusqlite::OptionalExtension;
use squeal_json::{object, to_string};
use std::{
    thread,
    time::{Duration, Instant},
};

#[path = "handover/killed.rs"]
pub(super) mod killed;
#[path = "handover/windows.rs"]
mod windows;

/// Long enough to stop it while it runs, short enough for the restart.
const SLOW_FAILING: &str = "import test from 'node:test';
test('slow edit', async () => {
  await new Promise((r) => setTimeout(r, 6000));
  throw Error('intentional');
});";

/// `x.test.mjs`'s row: (key, pending).
fn row(repo: &Repo, file: &str) -> Option<(Option<String>, Option<String>)> {
    db(repo)
        .query_row(
            "SELECT key, pending FROM test_file_keys WHERE worktree_id=?1 AND path=?2",
            [worktree(repo), file.to_owned()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .unwrap()
}

fn evidence(repo: &Repo) -> String {
    format!(
        "x row {:?}, y row {:?}, runs x {:?}, y {:?}, results x {:?}, revisions {:?}",
        row(repo, "x.test.mjs"),
        row(repo, "y.test.mjs"),
        runs(repo, "x.test.mjs"),
        runs(repo, "y.test.mjs"),
        results(repo, "x.test.mjs"),
        revisions(repo)
    )
}

/// The edit's PostToolBatch hooks until the store claims the file running.
fn running(repo: &Repo) -> String {
    edit(repo, SLOW_FAILING);
    let batch = object! {"tool_calls" => vec![object! {"tool_name" => "Edit"}]};
    until("x running", repo, || {
        claude(repo, "post-tool-batch", "PostToolBatch", batch.clone());
        row(repo, "x.test.mjs").is_some_and(|r| r.1.as_deref() == Some("running"))
    });
    row(repo, "x.test.mjs").unwrap().0.expect("a claimed key")
}

fn failed(repo: &Repo) -> usize {
    results(repo, "x.test.mjs")
        .iter()
        .filter(|r| r.0 == "slow edit" && r.2 == "fail")
        .count()
}

fn wait_failed(repo: &Repo, n: usize) {
    let by = Instant::now() + Duration::from_secs(45);
    while failed(repo) < n && Instant::now() < by {
        thread::sleep(Duration::from_millis(100));
    }
}

pub(super) fn start(repo: &Repo) {
    let out = repo.cli().arg("start").output().unwrap();
    assert!(out.status.success(), "{out:?}");
}

/// A slow failing edit running when the stop arrives, then explicit start.
fn interrupted_then_started(stop_args: &[&str]) {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    let key = running(&repo);
    stop(&repo, stop_args);
    let at_stop = evidence(&repo);
    eprintln!("394 at stop {stop_args:?}: {at_stop}");
    let at_stop_row = row(&repo, "x.test.mjs");
    // No validation while stopped.
    let ran = runs(&repo, ".test.mjs");
    thread::sleep(Duration::from_secs(2));
    assert_eq!(runs(&repo, ".test.mjs"), ran, "{}", evidence(&repo));
    assert_eq!(failed(&repo), 0, "{}", evidence(&repo));

    start(&repo);
    wait_failed(&repo, 1);
    let after = evidence(&repo);
    eprintln!(
        "394 after start {stop_args:?}: {after}; status {}",
        to_string(&status(&repo))
    );
    // Durable at the same key through the stop, then run after start.
    assert_eq!(
        (at_stop_row, failed(&repo)),
        (Some((Some(key.clone()), Some("queued".into()))), 1),
        "at stop: {at_stop}; after start: {after}"
    );
    // Once, at the same key, and no longer pending.
    thread::sleep(Duration::from_secs(2));
    assert_eq!(failed(&repo), 1, "{}", evidence(&repo));
    assert_eq!(
        row(&repo, "x.test.mjs"),
        Some((Some(key), None)),
        "{}",
        evidence(&repo)
    );
    let x_runs = runs(&repo, "x.test.mjs");
    assert_eq!(x_runs.len(), ran.len() + 1, "{}", evidence(&repo));
    // The dormant miss stays a lookup-only miss.
    assert!(runs(&repo, "y.test.mjs").is_empty(), "{}", evidence(&repo));
    assert!(
        results(&repo, "y.test.mjs").is_empty(),
        "{}",
        evidence(&repo)
    );
}

#[test]
fn a_held_stop_hands_running_work_to_the_explicit_start() {
    interrupted_then_started(&["--until-start"]);
}

#[test]
fn an_ordinary_stop_hands_running_work_to_the_explicit_start() {
    interrupted_then_started(&[]);
}

/// Negative: with no start, nothing runs and the owed row stays.
#[test]
fn without_a_start_the_owed_file_stays_owed_and_idle() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    let key = running(&repo);
    stop(&repo, &["--until-start"]);
    let ran = runs(&repo, ".test.mjs");
    thread::sleep(Duration::from_secs(8));
    let context = evidence(&repo);
    assert_eq!(runs(&repo, ".test.mjs"), ran, "{context}");
    assert_eq!(failed(&repo), 0, "{context}");
    assert_eq!(
        row(&repo, "x.test.mjs"),
        Some((Some(key), Some("queued".into()))),
        "{context}"
    );
}

/// Control: a file whose result committed before the stop is not replayed.
#[test]
fn completed_before_the_stop_is_not_replayed() {
    let repo = repo(None, ORIGINAL);
    register(&repo);
    saved(&repo);
    // Also the second look at its new failure, which a stop would leave owed (032-904).
    super::live_edit(&repo, super::FAILING, |repo| {
        let ran = runs(repo, "x.test.mjs");
        ran.len() == 2 && ran.iter().all(|r| r.1.as_deref() == Some("completed"))
    });
    let before = (runs(&repo, ".test.mjs"), results(&repo, "x.test.mjs"));
    let x = row(&repo, "x.test.mjs");
    stop(&repo, &["--until-start"]);
    assert_eq!(row(&repo, "x.test.mjs"), x, "{}", evidence(&repo));
    start(&repo);
    thread::sleep(Duration::from_secs(8));
    let after = evidence(&repo);
    assert_eq!(
        (runs(&repo, ".test.mjs"), results(&repo, "x.test.mjs")),
        before,
        "{after}"
    );
    assert_eq!(x.and_then(|r| r.1), None, "{after}");
}
