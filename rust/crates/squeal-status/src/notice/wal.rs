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
    let (started, wait_for_git) = sync_channel(0);
    let (resume, wait_for_writer) = sync_channel(0);
    std::thread::scope(|scope| {
        let notice = scope.spawn(|| {
            no_daemon_notice_with(&root, 100.0, &"squeal".into(), move |_| {
                started.send(()).unwrap();
                wait_for_writer
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
                Some(vec![])
            })
        });
        wait_for_git.recv_timeout(Duration::from_secs(5)).unwrap();
        writer.execute("DELETE FROM file_hashes", []).unwrap();
        let checkpoint: (i64, i64, i64) = writer
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap();
        resume.send(()).unwrap();
        assert_eq!(checkpoint, (0, 0, 0), "busy, log, checkpointed");
        assert!(notice.join().unwrap().is_some());
    });
    drop(writer);
    fs::remove_dir_all(root).unwrap();
}

fn scratch(name: &str) -> (PathBuf, Connection) {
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
