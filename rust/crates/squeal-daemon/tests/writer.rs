use rusqlite::Connection;
use squeal_daemon::scratch::Scratch;
use squeal_daemon::writer::{Completion, Job, Priority, Ticket, Writers, snapshot};
use squeal_store::StoreKind;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::time::{Duration, Instant};

fn fixture() -> (tempfile::TempDir, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git init -q"])
            .current_dir(&root)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .status()
            .unwrap()
            .success()
    );
    (tmp, Scratch::initialize(&root).unwrap())
}

fn wait<T>(mut ticket: Ticket<T>) -> Completion<T> {
    let start = Instant::now();
    loop {
        if let Some(result) = ticket.poll() {
            return result;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn count(db: &Connection) -> rusqlite::Result<i64> {
    db.query_row("SELECT count(*) FROM meta", [], |row| row.get(0))
}

#[test]
fn rollback_returns_the_owned_job_without_publishing_partial_state() {
    let (_tmp, scratch) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    for kind in StoreKind::ALL {
        let writer = writers.writer(kind);
        let payload = String::from("frozen");
        let job = Job::new("root", Priority::Ledger, move |tx| {
            tx.execute("INSERT INTO meta VALUES('pending', ?)", [&payload])?;
            tx.query_row("SELECT value FROM meta WHERE key='prerequisite'", [], |r| {
                r.get::<_, String>(0)
            })
        });
        let Completion::RolledBack { job, .. } = wait(writer.submit(job).unwrap()) else {
            panic!()
        };
        assert_eq!(snapshot(&scratch, kind, |tx| count(tx)).unwrap(), 0);
        let seed = Job::new("peer", Priority::Ledger, |tx| {
            tx.execute("INSERT INTO meta VALUES('prerequisite','ready')", [])
        });
        assert!(matches!(
            wait(writer.submit(seed).unwrap()),
            Completion::Committed(1)
        ));
        let Completion::Committed(value) = wait(writer.submit(job).unwrap()) else {
            panic!()
        };
        assert_eq!(value, "ready");
        assert_eq!(snapshot(&scratch, kind, |tx| count(tx)).unwrap(), 2);
    }
    writers.close().unwrap();
}

#[path = "writer/ordering.rs"]
mod ordering;
#[path = "writer/schema.rs"]
mod schema;

fn insert(root: &'static str, priority: Priority, key: &'static str) -> Job<usize> {
    Job::new(root, priority, move |tx| {
        tx.execute("INSERT INTO meta VALUES(?, '1')", [key])
    })
}

fn committed<T: std::fmt::Debug>(ticket: Ticket<T>) -> T {
    match wait(ticket) {
        Completion::Committed(value) => value,
        other => panic!("expected commit, got {other:?}"),
    }
}

#[test]
fn panic_then_failed_commit_cannot_poison_peer_and_unknown_is_not_replayed() {
    let (_tmp, scratch) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    for kind in StoreKind::ALL {
        let writer = writers.writer(kind);
        let panic = Job::<()>::new("A", Priority::Ledger, |tx| {
            tx.execute("INSERT INTO meta VALUES('partial','1')", [])?;
            panic!("fault injected");
        });
        assert!(matches!(
            wait(writer.submit(panic).unwrap()),
            Completion::RolledBack { .. }
        ));
        // Force a deferred constraint error at COMMIT, not at apply.
        let fail = Job::new("A", Priority::Ledger, |tx| {
            tx.execute_batch("CREATE TEMP TABLE parent(id INTEGER PRIMARY KEY);
                CREATE TEMP TABLE child(id INTEGER REFERENCES parent(id) DEFERRABLE INITIALLY DEFERRED);
                INSERT INTO child VALUES(1);
                INSERT INTO meta VALUES('deferred','1');")?;
            Ok(42)
        });
        assert!(matches!(
            wait(writer.submit(fail).unwrap()),
            Completion::RolledBack { .. }
        ));
        // Deliberate violation of the job contract: the outer COMMIT loses
        // proof of what happened. Even an error must not invite replay.
        let lost = Job::new("A", Priority::Edit, |tx| {
            tx.execute_batch("INSERT INTO meta VALUES('committed','1'); COMMIT;")
        });
        assert!(matches!(
            wait(writer.submit(lost).unwrap()),
            Completion::Ambiguous(_)
        ));
        committed(writer.fence("A").unwrap());
        assert_eq!(snapshot(&scratch, kind, |tx| count(tx)).unwrap(), 1);
        committed(
            writer
                .submit(insert("B", Priority::Ledger, "peer"))
                .unwrap(),
        );
        let stats = writer.stats();
        assert_eq!((stats.failures, stats.ambiguous, stats.commits), (3, 1, 1));
    }
    writers.close().unwrap();
}

#[test]
fn busy_never_calls_apply_or_hangs_and_measures_lock_not_queue() {
    let (_tmp, scratch) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    for kind in StoreKind::ALL {
        let writer = writers.writer(kind);
        let db = schema::external(&scratch, kind);
        db.execute_batch("BEGIN IMMEDIATE").unwrap();
        let task = insert("A", Priority::Edit, "after");
        let Completion::RolledBack { job, error } = wait(writer.submit(task).unwrap()) else {
            panic!()
        };
        assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);
        let stats = writer.stats();
        assert_eq!(stats.busy_attempts, 7);
        assert!(stats.busy >= Duration::from_millis(63));
        assert_eq!(stats.failures, 1);
        db.execute_batch("ROLLBACK").unwrap();
        assert_eq!(committed(writer.submit(job).unwrap()), 1);
        assert_eq!(count(&db).unwrap(), 1);
    }
    writers.close().unwrap();
}

#[test]
fn idle_truncates_and_shrinks_then_wakes_each_store() {
    let (_tmp, scratch) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    for kind in StoreKind::ALL {
        let writer = writers.writer(kind);
        committed(
            writer
                .submit(insert("A", Priority::Edit, "before"))
                .unwrap(),
        );
    }
    for kind in StoreKind::ALL {
        let writer = writers.writer(kind);
        let deadline = Instant::now() + Duration::from_secs(5);
        while !writer.stats().idle {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        let stats = writer.stats();
        assert!(stats.shrinks > 0);
        assert_eq!((stats.maintenance_errors, stats.checkpoint_busy), (0, 0));
        let path = scratch.database(kind).unwrap();
        assert_eq!(
            path.with_extension("sqlite-wal").metadata().unwrap().len(),
            0
        );
        committed(
            writer
                .submit(insert("A", Priority::Ledger, "after"))
                .unwrap(),
        );
        assert_eq!(snapshot(&scratch, kind, |tx| count(tx)).unwrap(), 2);
    }
    writers.close().unwrap();
}
