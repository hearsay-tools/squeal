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
