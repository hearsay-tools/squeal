use super::fixture::*;
use squeal_daemon::{
    journal::{Journal, Progress},
    ledger, results,
    writer::{Completion, Job, Priority},
};
use squeal_engine::outcomes::Kind;

#[test]
fn retire_drops_unsent_retry_before_replacement() {
    let repo = Repo::new();
    let mut a = repo.start("old");
    let id = a.engine().worktree().to_owned();
    a.engine_mut().step_granted(0, 1000).unwrap();
    repo.rollback(&mut a);
    a.retire().unwrap();
    // There is no independent retry handle. No A writes survive teardown.
    let mut b = repo.start("new");
    assert!(repo.read(|tx| ledger::load(tx, &id)).rows.is_empty());
    b.engine_mut().step_granted(0, 2000).unwrap();
    assert!(commit(&mut b).is_empty());
    b.retire().unwrap();
    assert_eq!(repo.writer.stats().commits, 3); // A and B register, B revision
    assert_eq!(repo.writer.stats().failures, 1);
}

#[test]
fn committed_but_no_matching_ack_poison_until_reseed() {
    let repo = Repo::new();
    let mut a = repo.start("old");
    a.engine_mut().step_granted(0, 1000).unwrap();
    assert!(matches!(a.poll(1000).unwrap(), Progress::Pending));
    until(|| repo.writer.stats().commits == 2);
    // Fault: someone else consumed the pending token behind the journal's back.
    a.engine_mut().ack(1).unwrap();
    assert!(a.poll(1000).is_err());
    assert!(a.poll(1000).is_err());
    assert!(a.refresh_shared().is_err());
    a.retire().unwrap();
    let mut b = repo.start("reseeded");
    assert!(b.engine().ledger().paths().lookup(b"tracked").is_some());
    b.engine_mut().step_granted(0, 2000).unwrap();
    assert!(commit(&mut b).is_empty());
    b.retire().unwrap();
}

const FAIL: &str =
    "import test from 'node:test'; test('one',()=>{});test('two',()=>{throw Error('ouch')});";

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn result_retry_keeps_logs_and_run_then_damaged_snapshot_cannot_be_a_hit() {
    let repo = Repo::live(FAIL, true);
    let mut a = repo.start("failure");
    result(&mut a);
    let run = a.engine().pending_run().unwrap();
    let path = run.log_dir.to_path_buf();
    let id = run.batch.run.clone();
    repo.rollback(&mut a);
    a.engine_mut().step_granted(2, 2000).unwrap();
    assert!(path.exists());
    assert!(a.engine().active_tier().is_some());
    assert!(repo.read(|tx| results::load(tx, &id.worktree)).is_empty());
    let news = commit(&mut a);
    assert_eq!(news.len(), 1);
    assert_eq!(news[0].transition.kind, Kind::FirstSeenFail);
    assert_eq!(news[0].at, 1000);
    assert!(!path.exists());
    assert!(a.engine().active_tier().is_none());
    let known = a.engine().status().files.remove(0).known.unwrap();
    assert_eq!(known.run, id);
    assert_eq!(known.states.len(), 3);
    assert_eq!(repo.read(|tx| results::load(tx, &id.worktree))[0].1, known);
    a.retire().unwrap();
    let db = repo.fault_db();
    assert_eq!(
        db.execute("DELETE FROM known_states WHERE outcome='fail'", [])
            .unwrap(),
        1
    );
    assert_eq!(
        db.execute("DELETE FROM file_hashes WHERE path='tracked'", [])
            .unwrap(),
        1
    );
    drop(db);
    let mut b = repo.start("partial");
    assert!(
        repo.read(|tx| ledger::load(tx, &id.worktree))
            .exact
            .is_none()
    );
    ready(&mut b);
    let file = b.engine().status().files.remove(0);
    assert!(!file.current);
    assert!(file.known.is_none());
    let hits: i64 = repo.read(|tx| {
        tx.query_row(
            "SELECT count(*) FROM known_states WHERE validity='current'",
            [],
            |r| r.get(0),
        )
    });
    assert_eq!(hits, 0);
    b.retire().unwrap();
}

fn await_error(j: &mut Journal) {
    until(|| match j.poll(1000) {
        Ok(Progress::Pending) => false,
        Err(_) => true,
        _ => panic!("must not acknowledge or notify"),
    });
    assert!(j.poll(1000).is_err());
    assert!(j.engine().pending_run().is_some());
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn ambiguity_discards_result_and_never_resubmits() {
    let repo = Repo::live(FAIL, true);
    let mut a = repo.start("ambiguous");
    result(&mut a);
    // Test only: force SQLite to end this transaction inside the real apply.
    // The writer cannot prove rollback. Its connection (and TEMP trigger) dies.
    let mut install = repo
        .writer
        .submit(Job::new("fault", Priority::Edit, |tx| {
            tx.execute_batch(
                "CREATE TEMP TRIGGER fault AFTER INSERT ON main.transitions
         BEGIN SELECT RAISE(ROLLBACK,'injected error'); END;",
            )
        }))
        .unwrap();
    until(|| match install.poll() {
        None => false,
        Some(Completion::Committed(())) => true,
        other => panic!("{other:?}"),
    });
    let before = repo.writer.stats();
    await_error(&mut a);
    assert_eq!(repo.writer.stats().ambiguous, before.ambiguous + 1);
    assert_eq!(repo.writer.stats().submitted, before.submitted + 1);
    a.retire().unwrap();
    let mut restored = repo.start("restarted");
    ready(&mut restored);
    assert!(restored.engine().status().files[0].known.is_none());
    let n: i64 = repo.read(|tx| {
        tx.query_row(
            "SELECT (SELECT count(*) FROM transitions)+count(*) FROM runs",
            [],
            |r| r.get(0),
        )
    });
    assert_eq!(n, 0);
    restored.retire().unwrap();
}

#[test]
fn wrong_clone_writer_cannot_record_the_registration() {
    let repo = Repo::new();
    let other = Repo::new();
    let reg = repo.registration(&repo.root, "misrouted");
    assert!(Journal::start(&repo.scratch, &other.writer, reg, 0, 1000).is_err());
    let n: i64 = other.read(|tx| tx.query_row("SELECT count(*) FROM worktrees", [], |r| r.get(0)));
    assert_eq!(n, 0);
}

#[test]
fn a_full_queue_cannot_leave_late_writes_after_retirement() {
    use std::{sync::mpsc, time::Duration};
    let repo = Repo::new();
    let mut a = repo.start("full");
    let id = a.engine().worktree().to_owned();
    a.engine_mut().step_granted(0, 1000).unwrap();
    let (release, gate) = mpsc::channel();
    // Test only. Block the active writer, then fill every waiting slot with fences.
    let _active = repo
        .writer
        .submit(Job::new("stall", Priority::Edit, move |_| {
            gate.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(())
        }))
        .unwrap();
    until(|| repo.writer.stats().active);
    for _ in 0..squeal_daemon::writer::CAPACITY {
        drop(repo.writer.fence("stall").unwrap());
    }
    assert!(matches!(a.poll(1000).unwrap(), Progress::Pending));
    assert_eq!(repo.writer.stats().full, 1);
    release.send(()).unwrap();
    a.retire().unwrap();
    let b = repo.start("replacement");
    assert!(repo.read(|tx| ledger::load(tx, &id)).rows.is_empty());
    b.retire().unwrap();
}
