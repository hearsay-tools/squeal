//! The notice must not pin the writer's WAL during a potentially unbounded git wait.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::sync_channel;
use std::time::Duration;

use rusqlite::Connection;

use super::{StorePaths, no_daemon_notice_with, worktree_id_for};

#[test]
fn a_blocked_git_does_not_prevent_wal_reset() {
    let (root, writer) = scratch("blocked");
    let id = worktree_id_for(&root).unwrap();
    writer
        .execute(
            "INSERT INTO meta VALUES (?1, ?2)",
            (
                format!("daemon-bootstrapped:{id}"),
                format!("1 {}", "a".repeat(40)),
            ),
        )
        .unwrap();
    let (started, wait_for_git) = sync_channel(0);
    let (resume, wait_for_writer) = sync_channel(0);
    std::thread::scope(|scope| {
        let notice = scope.spawn(|| {
            no_daemon_notice_with(&root, 100.0, &"squeal".into(), move |_| {
                started.send(()).unwrap();
                wait_for_writer
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
                Some(vec!["new.ts".into()])
            })
        });
        wait_for_git.recv_timeout(Duration::from_secs(5)).unwrap();
        // Change both sides of the comparison. The notice must use the old store
        // (revision zero and its boot HEAD) but the worktree as it is after git.
        writer.execute("DELETE FROM file_hashes", []).unwrap();
        writer
            .execute(
                "INSERT INTO revisions VALUES (?1, 1, 1, NULL, 1, 'watch', '[]')",
                [&id],
            )
            .unwrap();
        fs::write(root.join(".git/HEAD"), "b".repeat(40)).unwrap();
        fs::write(root.join("new.ts"), "").unwrap();
        let checkpoint: (i64, i64, i64) = writer
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap();
        resume.send(()).unwrap();
        assert_eq!(checkpoint, (0, 0, 0), "busy, log, checkpointed");
        let expected = concat!(
            "No daemon is running for this worktree, so these results are as of revision 0, ",
            "before the commit now at HEAD (bbbbbbb) and changes on disk to 2 files ",
            "(gone.ts, new.ts); the next hook or `squeal start` brings them up to date."
        );
        assert_eq!(notice.join().unwrap(), Some(expected.into()));
    });
    drop(writer);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_live_daemon_or_empty_cache_skips_git() {
    let (root, writer) = scratch("skip");
    writer
        .execute(
            "INSERT INTO worktrees VALUES (?1, 'root', 'common', 1, 0, 'socket', 0, 100, 5, 'v')",
            [worktree_id_for(&root).unwrap()],
        )
        .unwrap();
    let command = "squeal".into();
    let skip = |now| no_daemon_notice_with(&root, now, &command, |_| panic!("started git"));
    assert_eq!(skip(100.0), None);
    // Once the heartbeat lapses, only an empty cache prevents the call.
    assert!(no_daemon_notice_with(&root, 111.0, &command, |_| Some(vec![])).is_some());
    writer.execute("DELETE FROM file_hashes", []).unwrap();
    assert_eq!(skip(111.0), None);
    drop(writer);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_failed_git_suppresses_even_a_changed_head() {
    let (root, writer) = scratch("revision");
    writer
        .execute(
            "INSERT INTO revisions VALUES (?1, 7, 62000, ?2, 1, 'watch', '[]')",
            (worktree_id_for(&root).unwrap(), "b".repeat(40)),
        )
        .unwrap();
    let command = "squeal".into();
    assert_eq!(
        no_daemon_notice_with(&root, 100.0, &command, |_| None),
        None
    );
    let expected = concat!(
        "No daemon is running for this worktree, so these results are as of revision ",
        "7 (00:01:02 UTC), before the commit now at HEAD (aaaaaaa) and changes on disk ",
        "to 1 file (gone.ts); the next hook or `squeal start` brings them up to date."
    );
    assert_eq!(
        no_daemon_notice_with(&root, 100.0, &command, |_| Some(vec![])),
        Some(expected.into())
    );
    drop(writer);
    fs::remove_dir_all(root).unwrap();
}

pub(super) fn scratch(name: &str) -> (PathBuf, Connection) {
    let root =
        std::env::temp_dir().join(format!("squeal-notice-wal-{name}-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let paths = StorePaths::of(&root.join(".git"));
    fs::create_dir_all(&paths.dir).unwrap();
    fs::write(root.join(".git/HEAD"), "a".repeat(40)).unwrap();
    let writer = Connection::open(paths.store).unwrap();
    let schema = include_str!("../../../../../test/contracts/store/schema.sql");
    writer
        .execute_batch(schema.split_once("-- database: code.sqlite").unwrap().0)
        .unwrap();
    writer
        .execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0")
        .unwrap();
    writer.busy_timeout(Duration::ZERO).unwrap();
    writer
        .execute(
            "INSERT INTO file_hashes VALUES (?1, 'gone.ts', 0, 0, 0, 0, 'hash')",
            [worktree_id_for(&root).unwrap()],
        )
        .unwrap();
    (root, writer)
}
