//! 032-638: what a wait for a run costs while the run goes on.
use super::*;
use std::sync::atomic::Ordering::SeqCst;

#[test]
fn a_long_wait_asks_the_daemon_rarely_and_hears_of_the_end_soon() {
    let daemon = cap::with(Duration::ZERO, Duration::from_secs(30), |live| {
        let db = live.layout.database(squeal_store::StoreKind::Main).unwrap();
        let db = rusqlite::Connection::open(db).unwrap();
        db.execute_batch(&format!(
            "PRAGMA journal_mode=WAL; PRAGMA user_version=1;
             CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT);
             CREATE TABLE checkpoints (id TEXT PRIMARY KEY, worktree_id TEXT, revision INTEGER,
               completed_at INTEGER, end_state TEXT);
             INSERT INTO checkpoints VALUES('all','{}',1,NULL,NULL);",
            worktree_id_for(&live.root).unwrap()
        ))
        .unwrap();
        thread::scope(|scope| {
            let ended = scope.spawn(move || {
                thread::sleep(Duration::from_millis(2500));
                let sql = "UPDATE checkpoints SET completed_at=2, end_state='completed'";
                db.execute(sql, []).unwrap();
                Instant::now()
            });
            live.wait_checkpoint("all", 1, (false, false), &mut None)
                .unwrap();
            // A quarter of a second, and the rest for a slow computer.
            assert!(ended.join().unwrap().elapsed() < Duration::from_secs(1));
        });
    });
    // At the start, after each second and at the end.
    let asked = daemon.reads.load(SeqCst);
    assert!((2..=5).contains(&asked), "{asked} questions in 2.5 s");
}
