//! 032-394: a retiring journal hands its unfinished selection to the next
//! start as `queued`. The writer settles a claimed file only on its own
//! run's committed witness, never on another result at the key, and the
//! next start's planner hit, not the mark, decides whether it runs again.
use super::*;
use squeal_daemon::{
    journal::{Journal, fence},
    writer::{Completion, Job, Priority},
};
use squeal_store::repos::TestFileRef;
use std::{
    cell::Cell,
    fs,
    path::{Path, PathBuf},
};

/// Lookup-only, so only owed work runs. `x` runs while the flag exists.
fn repo() -> (Repo, PathBuf) {
    repo_with(|held| {
        format!(
            "import test from 'node:test';import fs from 'node:fs';
            test('works',async()=>{{while(fs.existsSync({held:?}))await new Promise(r=>setTimeout(r,20))}});"
        )
    })
}

fn repo_with(test: impl FnOnce(&Path) -> String) -> (Repo, PathBuf) {
    let flag = std::cell::RefCell::new(PathBuf::new());
    let repo = Repo::init(|root| {
        let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
        let held = root.parent().unwrap().join("hold");
        let policy = format!(
            r#"{{"nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
              "coverage":{{"enabled":false}}}}"#
        );
        fs::write(root.join("squeal.config.json"), policy).unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        fs::write(root.join("x.test.mjs"), test(&held)).unwrap();
        *flag.borrow_mut() = held;
    });
    (repo, flag.into_inner())
}

fn x() -> TestFileRef {
    TestFileRef::new("app", "x.test.mjs")
}

fn row(repo: &Repo, wt: &str) -> (Option<String>, Option<String>) {
    repo.read(|tx| {
        tx.query_row(
            "SELECT key,pending FROM test_file_keys WHERE worktree_id=? AND path='x.test.mjs'",
            [wt],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    })
}

fn runs(repo: &Repo) -> i64 {
    repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0)))
}

fn published(j: &mut Journal) {
    assert!(drive(j, |j| j.engine().control().ready).is_empty());
}

/// A forced run of `x` (the only way to run under lookup-only), held running.
fn running(j: &mut Journal, hold: &Path) {
    fs::write(hold, "").unwrap();
    j.engine_mut().request_forced(&[x()], u64::MAX).unwrap();
    drive(j, |j| j.engine().control().running);
}

/// No run starts for a while.
fn quiet(j: &mut Journal) {
    let steps = Cell::new(0);
    drive(j, |j| {
        assert!(!j.engine().control().running, "owed work ran again");
        steps.set(steps.get() + 1);
        steps.get() > 150
    });
}

/// The next start: returns it once it is published and quiet, or has run once.
fn next(repo: &Repo, name: &str, runs_before: i64, expect_run: bool) -> Journal {
    let mut j = repo.start(name);
    published(&mut j);
    if expect_run {
        drive(&mut j, |j| {
            !j.engine().control().running && runs(repo) == runs_before + 1
        });
    }
    quiet(&mut j);
    assert_eq!(runs(repo), runs_before + i64::from(expect_run));
    j
}

#[test]
#[ignore = "requires paired Node executables"]
fn an_interrupted_rerun_is_queued_despite_an_earlier_result_at_its_key() {
    let (repo, hold) = repo();
    let mut j = repo.start("alpha");
    let wt = j.engine().worktree().to_owned();
    published(&mut j);
    j.engine_mut().request_forced(&[x()], u64::MAX).unwrap();
    drive(&mut j, |j| {
        runs(&repo) == 1 && !j.engine().control().running
    });
    let (key, _) = row(&repo, &wt);
    assert!(key.is_some());
    // The same key again: the shared result of the first run is no
    // acceptance of this one, which a stop interrupts.
    running(&mut j, &hold);
    j.retire().unwrap();
    assert_eq!(row(&repo, &wt), (key.clone(), Some("queued".into())));
    fs::remove_file(&hold).unwrap();
    // The first run's result is a planner hit: the debt settles, unrun.
    let j = next(&repo, "gamma", 1, false);
    assert_eq!(row(&repo, &wt), (key, None));
    j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_committed_result_whose_ack_is_lost_is_not_marked_again() {
    let (repo, _) = repo();
    let mut j = repo.start("alpha");
    let wt = j.engine().worktree().to_owned();
    published(&mut j);
    j.engine_mut().request_forced(&[x()], u64::MAX).unwrap();
    result(&mut j);
    assert!(matches!(j.poll(1000).unwrap(), Progress::Pending));
    // The writer commits; the engine never reads the reply.
    fence(&repo.writer, &wt).unwrap();
    assert_eq!(runs(&repo), 1);
    let (key, _) = row(&repo, &wt);
    j.retire().unwrap();
    assert_eq!(
        row(&repo, &wt),
        (key.clone(), None),
        "its own witness settles it"
    );
    let j = next(&repo, "gamma", 1, false);
    assert_eq!(row(&repo, &wt), (key, None));
    j.retire().unwrap();
}

/// The same lost ack, but the witness cannot prove the run: damaged (no
/// verified witness) or past the 1 MiB history budget (an error). Unproven
/// is owed, never a failed handover; the next start, which cannot trust the
/// withheld result either, runs it once.
#[test]
#[ignore = "requires paired Node executables"]
fn an_unprovable_committed_result_stays_owed_and_runs_once() {
    for (name, damage) in [
        ("broken", "'broken'".to_owned()),
        ("budget", "printf('%.*c', 1100000, 'x')".to_owned()),
    ] {
        let (repo, _) = repo();
        let mut j = repo.start("alpha");
        let wt = j.engine().worktree().to_owned();
        published(&mut j);
        j.engine_mut().request_forced(&[x()], u64::MAX).unwrap();
        result(&mut j);
        assert!(matches!(j.poll(1000).unwrap(), Progress::Pending));
        fence(&repo.writer, &wt).unwrap();
        let sql = format!("UPDATE meta SET value={damage} WHERE key LIKE 'dev.results.%'");
        assert_eq!(repo.fault_db().execute(&sql, []).unwrap(), 1, "{name}");
        let (key, _) = row(&repo, &wt);
        j.retire().unwrap();
        assert_eq!(row(&repo, &wt), (key, Some("queued".into())), "{name}");
        let j = next(&repo, "beta", 1, true);
        j.retire().unwrap();
    }
}

/// An accepted result whose witness exceeds the 1 MiB history budget the
/// handover reads with: unproven there, so the row is marked, but the next
/// start's own unbounded recovery reads it, hits and never runs it again.
#[test]
#[ignore = "requires paired Node executables"]
fn an_accepted_result_past_the_handover_budget_is_not_replayed() {
    let (repo, _) = repo_with(|_| {
        "import test from 'node:test';
        for (let i = 0; i < 1200; i++) test(String(i).padStart(1000, 'n'), () => {});"
            .into()
    });
    let mut j = repo.start("alpha");
    let wt = j.engine().worktree().to_owned();
    published(&mut j);
    j.engine_mut().request_forced(&[x()], u64::MAX).unwrap();
    result(&mut j);
    assert!(matches!(j.poll(1000).unwrap(), Progress::Pending));
    fence(&repo.writer, &wt).unwrap();
    let (key, _) = row(&repo, &wt);
    j.retire().unwrap();
    assert_eq!(row(&repo, &wt), (key.clone(), Some("queued".into())));
    let j = next(&repo, "beta", 1, false);
    assert_eq!(row(&repo, &wt), (key, None));
    j.retire().unwrap();
}

/// Control: the same cut before the commit hands the file over, and it runs once.
#[test]
#[ignore = "requires paired Node executables"]
fn a_rolled_back_result_is_handed_over_and_runs_once() {
    let (repo, _) = repo();
    let mut j = repo.start("alpha");
    let wt = j.engine().worktree().to_owned();
    published(&mut j);
    j.engine_mut().request_forced(&[x()], u64::MAX).unwrap();
    result(&mut j);
    repo.rollback(&mut j);
    assert_eq!(runs(&repo), 0);
    let (key, _) = row(&repo, &wt);
    j.retire().unwrap();
    assert_eq!(row(&repo, &wt), (key.clone(), Some("queued".into())));
    let j = next(&repo, "beta", 0, true);
    // 442: no claim here (only the live journal claims), so the accepted
    // rerun's own result write settles the mark at that key, before retiring.
    assert_eq!(row(&repo, &wt), (key.clone(), None));
    j.retire().unwrap();
    assert_eq!(row(&repo, &wt), (key.clone(), None));
    let j = next(&repo, "gamma", 1, false);
    assert_eq!(row(&repo, &wt), (key, None));
    j.retire().unwrap();
}

/// Negative control for the case above: the owed rerun times out. Its
/// unknown answer is no acceptance, so its result write leaves the mark.
#[test]
#[ignore = "requires paired Node executables"]
fn an_unaccepted_rerun_does_not_settle_the_mark() {
    let (repo, hold) = repo();
    let config = repo.root.join("squeal.config.json");
    let policy = fs::read_to_string(&config).unwrap();
    fs::write(
        &config,
        policy.replacen('{', r#"{"runner":{"timeoutMs":1500},"#, 1),
    )
    .unwrap();
    let mut j = repo.start("alpha");
    let wt = j.engine().worktree().to_owned();
    published(&mut j);
    j.engine_mut().request_forced(&[x()], u64::MAX).unwrap();
    result(&mut j);
    repo.rollback(&mut j);
    let (key, _) = row(&repo, &wt);
    j.retire().unwrap();
    assert_eq!(row(&repo, &wt), (key.clone(), Some("queued".into())));
    fs::write(&hold, "").unwrap();
    let mut j = repo.start("beta");
    published(&mut j);
    drive(&mut j, |j| {
        !j.engine().control().running && runs(&repo) == 1
    });
    let end: String = repo.read(|tx| tx.query_row("SELECT end_state FROM runs", [], |r| r.get(0)));
    assert_eq!(end, "timed-out");
    assert_eq!(row(&repo, &wt), (key, Some("queued".into())));
    fs::remove_file(&hold).unwrap();
    j.retire().unwrap();
}

#[path = "handover/audit.rs"]
mod audit;

#[path = "handover/claims.rs"]
mod claims;

#[path = "handover/killed.rs"]
mod killed;

#[path = "handover/unlisted.rs"]
mod unlisted;
