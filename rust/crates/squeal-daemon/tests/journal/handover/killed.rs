//! 032-885: a kill leaves no row that says which files waited. One number says
//! since which revision not all tests have run, and the revisions say the rest.
use super::{claims::kill, *};
use rusqlite::OptionalExtension;

/// `x` has passed, and nothing waits.
fn passed(repo: &Repo) -> Journal {
    let mut j = repo.start("alpha");
    published(&mut j);
    j.engine_mut().request_forced(&[x()], u64::MAX).unwrap();
    drive(&mut j, |j| runs(repo) == 1 && !j.engine().control().running);
    quiet(&mut j);
    j
}

/// A listed edit of `x` whose run no slot is free for.
fn waits(repo: &Repo, j: &mut Journal, text: &str) {
    let path = repo.root.join("x.test.mjs");
    let old = fs::read_to_string(&path).unwrap();
    let next = j.engine().ledger().number() + 1;
    fs::write(&path, format!("{old}{text}")).unwrap();
    j.engine_mut().hold_until(Some(u64::MAX));
    j.engine_mut().reconcile();
    drive(j, |j| {
        j.engine().ledger().number() == next && j.engine().control().ready
    });
    assert_eq!(runs(repo), 1);
}

fn since(repo: &Repo, wt: &str) -> Option<String> {
    let name = format!("dev.ledger.{wt}.unfinished");
    repo.read(|tx| {
        tx.query_row("SELECT value FROM meta WHERE key=?", [name], |r| r.get(0))
            .optional()
    })
}

#[test]
#[ignore = "requires paired Node executables"]
fn what_waited_at_a_kill_runs_once_after_the_next_start() {
    let (repo, _) = repo();
    let mut j = passed(&repo);
    let wt = j.engine().worktree().to_owned();
    waits(&repo, &mut j, "//1");
    let first = since(&repo, &wt);
    // A later edit that the test does not read moves nothing of it.
    fs::write(repo.root.join("other.md"), "1").unwrap();
    j.engine_mut().reconcile();
    drive(&mut j, |j| {
        j.engine().ledger().number() == 2 && j.engine().control().ready
    });
    assert_eq!(
        (since(&repo, &wt), first),
        (Some("0".into()), Some("0".into()))
    );
    kill(&repo, j);
    assert_eq!(row(&repo, &wt).1, None, "no row says that it waits");
    // Killed again before it could run.
    let mut j = repo.start("again");
    j.engine_mut().hold_until(Some(u64::MAX));
    published(&mut j);
    kill(&repo, j);
    assert_eq!(runs(&repo), 1);
    next(&repo, "beta", 1, true).retire().unwrap();
    next(&repo, "settled", 2, false).retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_kill_with_nothing_left_runs_nothing_at_the_next_start() {
    let (repo, _) = repo();
    let mut j = passed(&repo);
    waits(&repo, &mut j, "//1");
    j.engine_mut().hold_until(None);
    drive(&mut j, |j| {
        runs(&repo) == 2 && !j.engine().control().running
    });
    quiet(&mut j);
    kill(&repo, j);
    kill(&repo, next(&repo, "beta", 2, false));
    next(&repo, "gamma", 2, false).retire().unwrap();
}

/// Each file that waits has its own mark then, so the number goes.
#[test]
#[ignore = "requires paired Node executables"]
fn a_clean_stop_leaves_marks_and_no_number() {
    let (repo, _) = repo();
    let mut j = passed(&repo);
    let wt = j.engine().worktree().to_owned();
    waits(&repo, &mut j, "//1");
    j.retire().unwrap();
    assert_eq!(row(&repo, &wt).1.as_deref(), Some("queued"));
    assert_eq!(since(&repo, &wt), None);
    next(&repo, "beta", 1, true).retire().unwrap();
}
