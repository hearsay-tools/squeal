//! Another process holds a store's write lock for a moment while the daemon
//! starts: `squeal hold`, a stable beside it, a backup. The start waits.
use super::*;
use rusqlite::TransactionBehavior::Immediate;
use std::{sync::mpsc, thread};

/// Far longer than the retries of a serving daemon's writer (63 ms).
const HELD: Duration = Duration::from_millis(400);

/// Runs `during` while another connection writes to `store`.
fn beside_a_writer(r: &Repo, store: &str, during: impl FnOnce()) {
    let path = r.dir.join(store);
    let (locked, wait) = mpsc::channel();
    let writer = thread::spawn(move || {
        let mut db = Connection::open(path).unwrap();
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        let tx = db.transaction_with_behavior(Immediate).unwrap();
        locked.send(()).unwrap();
        thread::sleep(HELD);
        tx.commit().unwrap();
    });
    wait.recv().unwrap();
    during();
    writer.join().unwrap();
}

fn stopped() -> Repo {
    let r = Repo::new();
    r.run(&["start"], 0);
    r.run(&["stop"], 0);
    r
}

#[test]
fn a_start_waits_for_another_process_to_finish_its_write() {
    for store in ["store.sqlite", "code.sqlite", "lint.sqlite"] {
        let r = stopped();
        beside_a_writer(&r, store, || {
            r.run(&["start"], 0);
        });
    }
}

#[test]
fn a_hook_starts_the_daemon_beside_another_process_that_writes() {
    let r = stopped();
    beside_a_writer(&r, "store.sqlite", || r.session_start());
    let end = Instant::now() + Duration::from_secs(5);
    socket::ping(&r.layout().unwrap(), end).expect("a daemon serves");
}
