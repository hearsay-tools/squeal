use rusqlite::{Result, Transaction};
use squeal_daemon::consumers::*;
use squeal_daemon::launch::ServerGuard;
use squeal_daemon::scratch::Scratch;
use squeal_daemon::writer::{Completion, Job, Priority, Writers};
use squeal_hooks::Origin;
use squeal_store::StoreKind;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

fn git(root: &Path, args: &[&str]) {
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git \"$@\"", "git"])
            .args(args)
            .current_dir(root)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .status()
            .unwrap()
            .success()
    );
}

fn fixture() -> (tempfile::TempDir, Scratch, ServerGuard) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    (tmp, scratch, guard)
}

fn write<T: Send + 'static>(
    writers: &Writers,
    f: impl Fn(&Transaction<'_>) -> Result<T> + Send + 'static,
) -> T {
    let job = Job::new("root", Priority::Edit, f);
    let mut ticket = writers.writer(StoreKind::Main).submit(job).unwrap();
    let start = Instant::now();
    loop {
        match ticket.poll() {
            Some(Completion::Committed(value)) => return value,
            Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
                panic!("{error}")
            }
            None => {
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

fn main_key() -> Key {
    Key::new("root", "session", "main").unwrap()
}

#[test]
fn same_ms_replacement_fences_owed_clear() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    let register = |tx: &Transaction<'_>| {
        let opened = open(
            tx,
            &main_key(),
            &Origin::Start {
                source: Some("resume".into()),
            },
            &facts(100),
        )?;
        let owed = opened.consumer.read(tx, Slot::RegistrationOwed)?;
        assert_eq!(owed.primer(), Some(false));
        Ok(owed.clear())
    };
    let old = write(&writers, register);
    let new = write(&writers, register);
    write(&writers, move |tx| {
        assert!(!apply(tx, std::slice::from_ref(&old))?);
        assert!(apply(tx, std::slice::from_ref(&new))?);
        assert!(!apply(tx, std::slice::from_ref(&new))?);
        Ok(())
    });
    writers.close().unwrap();
}

fn start(source: &str) -> Origin {
    Origin::Start {
        source: Some(source.into()),
    }
}
fn facts(at: i64) -> Facts {
    Facts::new(at, squeal_hooks::Harness::ClaudeCode)
}
fn peer() -> Key {
    Key::new("root", "other", "main").unwrap()
}
fn state(tx: &Transaction<'_>, id: i64, outcome: &str) -> Result<()> {
    tx.execute(
        "INSERT OR IGNORE INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
         VALUES(?1,'test','app','x',?1,0,1)",
        [id],
    )?;
    tx.execute(
        "INSERT INTO known_states(worktree_id,check_id,outcome,validity,fingerprint)
         VALUES('root',?1,?2,'current',CASE WHEN ?2='fail' THEN 'F' END)
         ON CONFLICT(worktree_id,check_id) DO UPDATE SET
         outcome=excluded.outcome,fingerprint=excluded.fingerprint",
        rusqlite::params![id, outcome],
    )?;
    Ok(())
}

#[path = "consumers/lifecycle.rs"]
mod lifecycle;

#[path = "consumers/expiry.rs"]
mod expiry;

#[path = "consumers/boundaries.rs"]
mod boundaries;

#[path = "consumers/view.rs"]
mod view;

#[test]
fn harness_evidence_tracks_only_exact_generations_and_preserves_siblings() {
    use squeal_hooks::Harness::{ClaudeCode, Pi};
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        let first = open(tx, &main_key(), &start("startup"), &facts(10))?.consumer;
        let sibling = open(tx, &peer(), &start("startup"), &facts(10))?.consumer;
        let pi = Facts::new(10, Pi);
        let kept = open(tx, &main_key(), &start("compact"), &pi)?;
        assert_eq!(kept.consumer.harness(tx)?, ClaudeCode);
        let next = open(tx, &main_key(), &Origin::Register, &pi)?.consumer;
        assert!(first.harness(tx).is_err());
        assert_eq!(next.harness(tx)?, Pi);
        assert!(next.end(tx, 11)?);
        assert_eq!(sibling.harness(tx)?, ClaudeCode);
        for value in [r#"{"other\nmain":"unknown"}"#, "{}"] {
            tx.execute(
                "UPDATE meta SET value=? WHERE key='dev.consumer-harness:root'",
                [value],
            )?;
            assert!(sibling.harness(tx).is_err());
        }
        Ok(())
    });
    writers.close().unwrap();
}
