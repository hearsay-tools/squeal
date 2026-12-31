//! 032-453 (397 S2; 011 C4: a start queues again every file its rows leave
//! `queued` or `running`). A kill after the claim's COMMIT leaves this
//! root's row `running` with no owner. Only a dead claim of this root is
//! owed: never another worktree's, nor one a legacy daemon of this
//! worktree may still own (a fresh, missing or future heartbeat, no interval).
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

/// No handover, no retire: the next registration fences the writer.
pub(super) fn kill(repo: &Repo, j: Journal) {
    let wt = j.engine().worktree().to_owned();
    drop(j);
    fence(&repo.writer, &wt).unwrap();
}

/// A forced run of `x`, held, whose claim committed (the live journal's
/// Claims job: `running` at the selected key), then killed: no handover.
fn killed_claim(repo: &Repo, hold: &Path) -> (String, Option<String>) {
    let mut a = repo.start("alpha");
    let wt = a.engine().worktree().to_owned();
    published(&mut a);
    running(&mut a, hold);
    let (key, _) = row(repo, &wt);
    assert_eq!(
        repo.fault_db()
            .execute(
                "UPDATE main.test_file_keys SET pending='running' WHERE worktree_id=? AND key=?",
                (&wt, &key),
            )
            .unwrap(),
        1
    );
    kill(repo, a);
    fs::remove_file(hold).unwrap();
    assert_eq!(row(repo, &wt), (key.clone(), Some("running".into())));
    (wt, key)
}

/// A legacy daemon of this worktree, its heartbeat `age` ms old.
fn legacy(repo: &Repo, wt: &str, age: i64) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    repo.fault_db()
        .execute(
            "UPDATE worktrees SET daemon_socket='/nonexistent/legacy.sock',
             daemon_heartbeat_at=?, daemon_heartbeat_interval_ms=1000 WHERE id=?",
            (now - age, wt),
        )
        .unwrap();
}

/// The next start runs the owed file once and ends the row; a later start
/// runs nothing more.
fn owed_once(repo: &Repo, wt: &str, key: &Option<String>) {
    next(repo, "beta", 0, true).retire().unwrap();
    let j = next(repo, "settled", 1, false);
    assert_eq!(row(repo, wt), (key.clone(), None));
    j.retire().unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_killed_claim_is_owed_and_runs_once_at_the_next_start() {
    let (repo, hold) = repo();
    let (wt, key) = killed_claim(&repo, &hold);
    owed_once(&repo, &wt, &key);
}

/// A legacy daemon whose heartbeat is older than its grace is gone too.
#[test]
#[ignore = "requires paired Node executables"]
fn a_dead_legacy_daemons_claim_is_owed() {
    let (repo, hold) = repo();
    let (wt, key) = killed_claim(&repo, &hold);
    legacy(&repo, &wt, 60_000);
    owed_once(&repo, &wt, &key);
}

/// A legacy claim whose daemon is not proven gone is not taken over: no
/// duplicate execution, and its key is kept.
#[test]
#[ignore = "requires paired Node executables"]
fn an_unproven_legacy_claim_is_not_run_again() {
    let cases = [
        ("fresh", "daemon_heartbeat_at=daemon_heartbeat_at"),
        ("missing", "daemon_heartbeat_at=NULL"),
        ("future", "daemon_heartbeat_at=daemon_heartbeat_at+600000"),
        ("no interval", "daemon_heartbeat_interval_ms=NULL"),
        // Stale by the clock, but no positive interval proves a grace.
        (
            "zero interval",
            "daemon_heartbeat_at=daemon_heartbeat_at-600000, daemon_heartbeat_interval_ms=0",
        ),
        (
            "negative interval",
            "daemon_heartbeat_at=daemon_heartbeat_at-600000, daemon_heartbeat_interval_ms=-1000",
        ),
    ];
    for (name, set) in cases {
        let (repo, hold) = repo();
        let (wt, key) = killed_claim(&repo, &hold);
        legacy(&repo, &wt, 0);
        let changed = repo
            .fault_db()
            .execute(&format!("UPDATE worktrees SET {set} WHERE id=?"), [&wt])
            .unwrap();
        assert_eq!(changed, 1, "{name}");
        let j = next(&repo, name, 0, false);
        assert_eq!(row(&repo, &wt).0, key, "{name}");
        j.retire().unwrap();
    }
}

/// Another worktree's claim is never read, owed or touched.
#[test]
#[ignore = "requires paired Node executables"]
fn a_sibling_worktrees_claim_is_never_owed_here() {
    let (repo, hold) = repo();
    let peer = repo.linked();
    let (sibling, key) = {
        let mut p = repo.at(&peer, "sibling");
        let wt = p.engine().worktree().to_owned();
        published(&mut p);
        running(&mut p, &hold);
        let (key, _) = row(&repo, &wt);
        repo.fault_db()
            .execute(
                "UPDATE main.test_file_keys SET pending='running' WHERE worktree_id=?",
                [&wt],
            )
            .unwrap();
        kill(&repo, p);
        (wt, key)
    };
    fs::remove_file(&hold).unwrap();
    let j = next(&repo, "beta", 0, false);
    assert_eq!(row(&repo, &sibling), (key, Some("running".into())));
    j.retire().unwrap();
}
