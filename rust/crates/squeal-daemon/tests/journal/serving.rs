//! 032-393 (decision 22294): `Journal::start` records the serving
//! registration time in its registration transaction, sampled there, not the
//! caller's earlier `at`. A rollback after the write leaves the prior row; a
//! failure after the commit keeps the new one, as 0.1.812's registration beat.
use super::fixture::*;
use squeal_daemon::journal::Journal;
use squeal_keys::files::worktree_id;
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

fn wall() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn witness(repo: &Repo, root: &Path) -> Option<String> {
    let key = format!("dev.ledger.{}.serving", worktree_id(root.to_str().unwrap()));
    repo.read(|tx| {
        use rusqlite::OptionalExtension;
        tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
            .optional()
    })
}

fn at(repo: &Repo, root: &Path) -> i64 {
    witness(repo, root).unwrap().parse().unwrap()
}

fn start(repo: &Repo, name: &str) -> std::io::Result<Journal> {
    Journal::start(
        &repo.scratch,
        &repo.writer,
        repo.registration(&repo.root.clone(), name),
        0,
        100,
    )
}

/// Wait out the millisecond so two registrations cannot share one.
fn tick(after: i64) {
    while wall() <= after {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn each_root_records_its_own_registration_time_inside_the_transaction() {
    let repo = Repo::new();
    assert_eq!(witness(&repo, &repo.root), None);
    let before = wall();
    let a = repo.start("a");
    let after = wall();
    let first = at(&repo, &repo.root);
    assert!(
        (before..=after).contains(&first),
        "{before} {first} {after}"
    );
    a.retire().unwrap();
    let peer = repo.linked();
    assert_eq!(
        witness(&repo, &peer),
        None,
        "no row for an unregistered root"
    );
    tick(first);
    let before = wall();
    let b = repo.at(&peer, "b");
    let after = wall();
    assert!((before..=after).contains(&at(&repo, &peer)));
    assert_eq!(at(&repo, &repo.root), first, "a sibling leaves this row");
    b.retire().unwrap();
    // A later registration of the same root replaces it: one row each.
    tick(first);
    let c = repo.start("c");
    assert!(at(&repo, &repo.root) > first);
    c.retire().unwrap();
    let rows: i64 = repo.read(|tx| {
        tx.query_row(
            "SELECT count(*) FROM meta WHERE key GLOB 'dev.ledger.*.serving'",
            [],
            |r| r.get(0),
        )
    });
    assert_eq!(rows, 2);
}

/// The job writes the time, then `register` meets a conflicting identity:
/// the whole transaction rolls back, the new time with it.
#[test]
fn a_rollback_after_the_write_keeps_the_prior_registration_time() {
    let repo = Repo::new();
    let a = repo.start("a");
    let first = at(&repo, &repo.root);
    a.retire().unwrap();
    let row = || -> (String, i64) {
        repo.read(|tx| {
            tx.query_row("SELECT common_dir, registered_at FROM worktrees", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
        })
    };
    let (common, _) = row();
    let db = repo.fault_db();
    db.execute(
        "UPDATE worktrees SET common_dir='/conflict', registered_at=7",
        [],
    )
    .unwrap();
    tick(first);
    let err = start(&repo, "rolled-back").err().expect("register fails");
    assert!(
        err.to_string().contains("conflicting registration"),
        "{err}"
    );
    assert_eq!(
        row(),
        ("/conflict".into(), 7),
        "nothing in the job committed"
    );
    assert_eq!(at(&repo, &repo.root), first, "the write rolled back");
    // The conflict was the only obstacle: restored, a start writes again.
    db.execute("UPDATE worktrees SET common_dir=?", [&common])
        .unwrap();
    let b = repo.start("b");
    assert!(at(&repo, &repo.root) > first);
    b.retire().unwrap();
}

/// The snapshot load fails after the registration committed.
#[test]
fn a_failure_after_the_commit_keeps_the_new_registration_time() {
    let repo = Repo::new();
    let key = format!(
        "dev.ledger.{}.raw.zz",
        worktree_id(repo.root.to_str().unwrap())
    );
    repo.fault_db()
        .execute("INSERT INTO meta(key,value) VALUES (?,'bad')", [&key])
        .unwrap();
    let before = wall();
    let err = start(&repo, "failed").err().expect("the load fails");
    let after = wall();
    assert!(err.to_string().contains("bad raw ledger row"), "{err}");
    assert!((before..=after).contains(&at(&repo, &repo.root)));
}
