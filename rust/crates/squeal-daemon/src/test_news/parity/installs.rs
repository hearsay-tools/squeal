//! Each hook says whether the packages of its worktree are installed. All paths
//! are read for that once for each ledger, not for each hook (032-706).
use super::*;
use crate::{test_news::changes::SCANS, writer::Effect};

const LOCK: &str =
    "INSERT INTO file_hashes VALUES ('w','node_modules/.package-lock.json',1,1,1,1,'h')";
const NO_LOCK: &str = "DELETE FROM file_hashes WHERE path LIKE 'node_modules/%'";

/// As `ledger::apply` does, which gives its ledger a new stamp with the rows,
/// where a revision tells of them and where none does.
fn ledger(writers: &Writers, rows: &str) {
    let stamp = "INSERT INTO meta VALUES ('dev.ledger.w.stamp',hex(randomblob(16)))
        ON CONFLICT(key) DO UPDATE SET value=excluded.value";
    // No test file reads one of them.
    write(writers, &format!("{rows}; {stamp}"), Effect::no_result);
}

fn write(writers: &Writers, sql: &str, effect: fn() -> Effect) {
    let sql = sql.to_owned();
    let job = Job::journal("w", Priority::Ledger, move |tx, _| {
        tx.execute_batch(&sql)?;
        Ok(((), effect()))
    });
    let by = Instant::now() + Duration::from_secs(5);
    let done = writers.writer(Main).submit(job).unwrap().wait_until(by);
    assert!(matches!(done, Completion::Committed(())), "{done:?}");
}

/// What a hook says, and how often it read all paths for it. Its guard is that
/// of a read which knows nothing yet.
fn hook(s: &Scratch, pin: &Pin) -> (Option<bool>, usize) {
    SCANS.take();
    let read = snapshot(s, pin);
    let scans = SCANS.take();
    writer::snapshot(s, Main, |tx| {
        let (_, cold) = cache::scan(tx, pin, None)?;
        assert!(read.guard().same_digest(&cold.guard));
        assert_eq!(read.installed, cold.installed);
        Ok(())
    })
    .unwrap();
    (read.installed, scans)
}

#[test]
fn the_paths_of_a_worktree_are_read_once_for_each_ledger() {
    let (_tmp, s, writers, _db, pin, _) = fixture();
    ledger(
        &writers,
        "INSERT INTO file_hashes VALUES ('w','a.js',1,1,1,1,'h')",
    );
    assert_eq!(hook(&s, &pin), (Some(false), 1));
    for (what, effect) in [
        ("a contact", (|| Effect::Settlement) as fn() -> Effect),
        ("a turn", Effect::no_result),
        ("a session", || Effect::NoObservations),
        ("a whole listing", || Effect::Worktree),
    ] {
        write(
            &writers,
            "UPDATE consumers SET last_seen_at=last_seen_at+1",
            effect,
        );
        assert_eq!(hook(&s, &pin), (Some(false), 0), "{what}");
    }
}

/// An install writes only files that git ignores. No revision tells of them, and
/// no test has to read them.
#[test]
fn packages_that_come_and_go_without_a_revision_are_seen() {
    let (_tmp, s, writers, db, pin, _) = fixture();
    ledger(
        &writers,
        "INSERT INTO file_hashes VALUES ('w','a.js',1,1,1,1,'h')",
    );
    for _ in 0..2 {
        assert_eq!(hook(&s, &pin).0, Some(false));
        ledger(&writers, LOCK);
        assert_eq!(hook(&s, &pin).0, Some(true));
        ledger(&writers, NO_LOCK);
    }
    assert_eq!(hook(&s, &pin), (Some(false), 1));
    // Behind a link only the keys find them, and no row of a file moves.
    write(
        &writers,
        r#"INSERT INTO environments(hash,descriptor,recorded_at)
               VALUES ('e','{"installedDependencies":"sha"}',1);
           INSERT INTO worktree_environment_hashes VALUES ('w','p','e',1)"#,
        Effect::no_result,
    );
    assert_eq!(hook(&s, &pin), (Some(true), 0));
    write(
        &writers,
        "DELETE FROM worktree_environment_hashes",
        Effect::no_result,
    );
    assert_eq!(hook(&s, &pin), (Some(false), 0));
    // Another process, such as the stable, knows no stamp.
    db.execute_batch(LOCK).unwrap();
    assert_eq!(hook(&s, &pin), (Some(true), 1));
}

/// A store that no daemon of this version wrote: nothing says what its paths are
/// those of.
#[test]
fn without_a_stamp_each_hook_reads_the_paths() {
    let (_tmp, s, writers, _db, pin, _) = fixture();
    for _ in 0..2 {
        write(
            &writers,
            "UPDATE consumers SET last_seen_at=last_seen_at+1",
            Effect::no_result,
        );
        assert_eq!(hook(&s, &pin), (None, 1));
    }
}
