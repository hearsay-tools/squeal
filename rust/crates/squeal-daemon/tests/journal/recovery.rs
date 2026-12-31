use super::fixture::*;
use squeal_daemon::{
    journal::{self, Journal, Progress},
    ledger, results,
};
use squeal_engine::{
    assembly::Write,
    outcomes::{Kind, Outcome},
};
use std::fs;

fn commit_noop(repo: &Repo, j: &mut Journal) {
    let (token, Write::Revision(stage)) = j.engine().pending().unwrap() else {
        panic!("expected a reconciliation pass");
    };
    assert!(stage.number().is_none());
    assert!(!j.engine().pending_pass_changed());
    let id = j.engine().worktree().to_owned();

    let db = repo.fault_db();
    db.execute_batch("BEGIN IMMEDIATE").unwrap();
    let before = repo.writer.stats();
    assert!(matches!(j.poll(1000).unwrap(), Progress::Pending));
    journal::fence(&repo.writer, &id).unwrap();
    let after = repo.writer.stats();
    assert_eq!(after.busy_attempts, before.busy_attempts);
    assert_eq!(after.commits, before.commits + 1);
    assert_eq!(j.engine().pending().unwrap().0, token);
    assert!(matches!(j.poll(1000).unwrap(), Progress::Committed(v) if v.is_empty()));
    assert!(j.engine().pending().is_none());
    assert!(matches!(j.poll(1000).unwrap(), Progress::Idle));
    db.execute_batch("ROLLBACK").unwrap();
}

#[test]
fn noop_checks_the_cursor_at_its_fifo_position_and_never_acks_a_stale_pass() {
    use squeal_daemon::writer::{Completion, Job, Priority};
    let repo = Repo::new();
    let mut seed = repo.start("seed");
    seed.engine_mut().step(0, 1000).unwrap();
    assert!(commit(&mut seed).is_empty());
    seed.retire().unwrap();
    let mut control = repo.start("unchanged");
    control.engine_mut().step(0, 1000).unwrap();
    commit_noop(&repo, &mut control);
    control.retire().unwrap();

    let mut j = repo.start("stale");
    j.engine_mut().step(0, 1000).unwrap();
    let (token, Write::Revision(stage)) = j.engine().pending().unwrap() else {
        panic!()
    };
    assert!(stage.number().is_none() && !j.engine().pending_pass_changed());
    let id = j.engine().worktree().to_owned();
    let before = repo.read(|tx| ledger::load(tx, &id)).cursor;

    // Fault: only the nonce differs at this job's turn. A later edit restores
    // the original stamp before the journal even polls for the reply.
    let key = format!("dev.ledger.{id}.stamp");
    let original: String =
        repo.read(|tx| tx.query_row("SELECT value FROM meta WHERE key=?", [&key], |r| r.get(0)));
    let mut stale = original.clone();
    stale.replace_range(..1, if original.starts_with('0') { "1" } else { "0" });
    let change = |priority, value: String| {
        let key = key.clone();
        repo.writer
            .submit(Job::new(id.clone(), priority, move |tx| {
                tx.execute("UPDATE meta SET value=? WHERE key=?", [&value, &key])
            }))
            .unwrap()
    };
    let mut earlier = change(Priority::Prune, stale);
    assert!(matches!(j.poll(1000).unwrap(), Progress::Pending));
    let mut later = change(Priority::Edit, original);
    journal::fence(&repo.writer, &id).unwrap();
    for ticket in [&mut earlier, &mut later] {
        assert!(matches!(ticket.poll(), Some(Completion::Committed(1))));
    }
    assert_eq!(repo.read(|tx| ledger::load(tx, &id)).cursor, before);
    let Err(error) = j.poll(1000) else {
        panic!("expected stale cursor")
    };
    assert!(error.to_string().contains("stale ledger"), "{error}");
    assert!(j.poll(1000).is_err());
    assert_eq!(j.engine().pending().unwrap().0, token);
    j.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn fail_lost_ack_repeat_recover() {
    let fail = "import test from 'node:test'; test('works',()=>{throw Error('ouch')});";
    let repo = Repo::live(PASS, true);
    let mut first = repo.start("initial");
    assert!(settle(&mut first).is_empty());
    let id = first.engine().worktree().to_owned();
    let initial = first.engine().status().files.remove(0).known.unwrap();
    first.retire().unwrap();
    fs::write(repo.root.join("x.test.mjs"), fail).unwrap();
    let mut lost = repo.start("lost");
    result(&mut lost);
    let run = lost.engine().pending_run().unwrap();
    let run_id = run.batch.run.run_id.clone();
    assert_eq!(run.batch.files[0].transitions[0].kind, Kind::PassToFail);
    assert_eq!(repo.read(|tx| results::load(tx, &id))[0].1, initial);
    assert!(matches!(lost.poll(1000).unwrap(), Progress::Pending));
    lost.retire().unwrap();
    let mut restart = repo.start("again");
    ready(&mut restart);
    let file = restart.engine().status().files.remove(0);
    assert!(file.current);
    let failure = file.known.unwrap();
    assert_eq!(failure.run.run_id, run_id);
    let fingerprint = failure
        .states
        .iter()
        .find(|s| s.outcome == Outcome::Fail)
        .unwrap()
        .fingerprint
        .as_ref()
        .unwrap();
    restart.retire().unwrap();

    fs::write(repo.root.join("x.test.mjs"), format!("{fail}\n// repeat")).unwrap();
    let mut repeat = repo.start("repeat");
    assert!(settle(&mut repeat).is_empty());
    let repeated = repeat.engine().status().files.remove(0).known.unwrap();
    assert_ne!(failure.run.run_id, repeated.run.run_id);
    let repeated_fail = repeated
        .states
        .iter()
        .find(|s| s.outcome == Outcome::Fail)
        .unwrap();
    assert_eq!(repeated_fail.fingerprint.as_ref(), Some(fingerprint));
    repeat.retire().unwrap();
    fs::write(repo.root.join("x.test.mjs"), PASS).unwrap();
    let mut recover = repo.start("recover");
    let news = settle(&mut recover);
    assert_eq!(news.len(), 1);
    assert_eq!(news[0].transition.kind, Kind::FailToPass);
    assert_eq!(news[0].worktree, id);
    assert_eq!(news[0].revision, 3);
    let (runs, transitions): (i64, i64) = repo.read(|tx| {
        tx.query_row(
            "SELECT (SELECT count(*) FROM runs),count(*) FROM transitions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    });
    assert_eq!((runs, transitions), (4, 2));
    recover.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn stopped_ignored_add_survives_two_noops_but_not_incompatible_unnumbered_writes() {
    const LOCK: &str = "node_modules/.package-lock.json";
    let repo = Repo::live(PASS, false);
    let mut a = repo.start("cold");
    ready(&mut a);
    let id = a.engine().worktree().to_owned();
    // The first complete inventory queues a whole walk sweep (032-1150).
    // Drain it before taking a foreign write lock to measure the no-op alone.
    // One poll can collect a slice and the next submit its continuation.
    until(|| {
        journal::fence(&repo.writer, &id).unwrap();
        let before = repo.writer.stats().submitted;
        for _ in 0..2 {
            assert!(matches!(a.poll(1000).unwrap(), Progress::Idle));
        }
        repo.writer.stats().submitted == before
    });
    let evidence = || repo.read(|tx| ledger::load(tx, &id));
    let exact = evidence().exact.unwrap();
    assert!(exact.names.iter().any(|name| name == LOCK.as_bytes()));
    assert!(a.engine_mut().quiet().unwrap());
    for t in [30001, 90001] {
        a.engine_mut().step(t, t as i64 + 1000).unwrap();
        commit_noop(&repo, &mut a);
        assert!(a.engine().control().quiet);
        assert_eq!(evidence().exact.as_ref(), Some(&exact));
    }
    a.retire().unwrap();
    fs::write(
        repo.root.join(LOCK),
        r#"{"lockfileVersion":3,"packages":{}}"#,
    )
    .unwrap();
    let mut b = repo.start("recreated");
    let news = settle(&mut b);
    assert!(news.is_empty());
    assert_eq!(b.engine().control().revision, 1);
    let path: String = repo.read(|tx| {
        tx.query_row(
            "SELECT json_extract(changes,'$[0].path') FROM revisions
             WHERE number=1 AND json_extract(changes,'$[0].ignored')=1",
            [],
            |r| r.get(0),
        )
    });
    assert_eq!(path, LOCK);
    let pass = b.engine().status().files.remove(0);
    let read = |expected| repo.reader("journal/read.mjs", &[&id, &pass.key, expected]);
    let stationary = evidence().cursor;
    assert!(b.engine_mut().quiet().unwrap());
    for t in [30001, 90001] {
        b.engine_mut().step(t, t as i64 + 1000).unwrap();
        commit_noop(&repo, &mut b);
        assert!(b.engine().control().quiet);
        assert_eq!(evidence().cursor, stationary);
        read("pass");
    }
    b.retire().unwrap();
    assert!(evidence().exact.is_some());
    // Same bytes, changed inode and no numbered revision.
    let file = repo.root.join("tracked");
    let other = repo.root.join("replacement");
    fs::write(&other, "hello").unwrap();
    fs::rename(other, file).unwrap();
    let before = evidence().cursor;
    let mut interrupted = repo.start("before-stat");
    interrupted.engine_mut().step(0, 1000).unwrap();
    assert!(interrupted.engine().pending().is_some());
    interrupted.retire().unwrap();
    assert_eq!(evidence().cursor, before);
    read("pass");
    let mut c = repo.start("stat");
    c.engine_mut().step(0, 1000).unwrap();
    assert!(
        matches!(c.engine().pending(), Some((_, Write::Revision(stage))) if stage.number().is_none())
    );
    assert!(evidence().exact.is_some());
    repo.rollback(&mut c);
    assert_eq!(evidence().cursor, before);
    read("pass");
    assert!(matches!(c.poll(1000).unwrap(), Progress::Pending));
    c.retire().unwrap();
    assert_eq!(evidence().revision, 1);
    assert_ne!(evidence().cursor, before);
    assert!(evidence().exact.is_none());
    read("unknown");
    let mut d = repo.start("stat-restart");
    ready(&mut d);
    let restored = d.engine().status().files.remove(0);
    assert!(restored.current);
    assert_eq!(restored.known, pass.known);
    assert!(evidence().exact.is_some());
    read("pass");
    d.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn no_install_on_restart_withdraws_keys_and_a_later_install_clears_the_wait() {
    let repo = Repo::live(PASS, true);
    fs::write(
        repo.root.join("package.json"),
        r#"{"dependencies":{"example":"2"}}"#,
    )
    .unwrap();
    let lock = repo.root.join("node_modules/.package-lock.json");
    fs::write(&lock, "{}").unwrap();
    let mut seed = repo.start("seed");
    assert!(settle(&mut seed).is_empty());
    let key = format!("awaiting-install.{}", seed.engine().worktree());
    let stored = || -> (String, i64) {
        repo.read(|tx| {
            tx.query_row(
                "SELECT coalesce((SELECT value FROM meta WHERE key=?),'absent'),
                        count(key) FROM test_file_keys",
                [&key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
    };
    seed.retire().unwrap();

    fs::remove_file(&lock).unwrap();
    let mut missing = repo.start("missing");
    missing.engine_mut().step(0, 1000).unwrap();
    repo.rollback(&mut missing);
    assert_eq!(stored(), ("absent".into(), 1));
    assert!(commit(&mut missing).is_empty());
    assert_eq!(stored(), ("true".into(), 0));
    missing.retire().unwrap();

    fs::write(lock, "{}").unwrap();
    let mut restored = repo.start("restored");
    restored.engine_mut().step(0, 1000).unwrap();
    assert!(commit(&mut restored).is_empty());
    assert_eq!(stored(), ("false".into(), 0));
    restored.retire().unwrap();

    let mut same = repo.start("unchanged");
    same.engine_mut().step(0, 1000).unwrap();
    commit_noop(&repo, &mut same);
    same.retire().unwrap();
}
