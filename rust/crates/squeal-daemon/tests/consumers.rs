use rusqlite::{Result, Transaction};
use squeal_daemon::consumers::*;
use squeal_daemon::scratch::Scratch;
use squeal_daemon::writer::{Completion, Job, Priority, Writers};
use squeal_hooks::Origin;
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
                std::thread::yield_now();
            }
        }
    }
}

fn main_key() -> Key {
    Key::new("root", "session", "main").unwrap()
}

#[test]
fn same_ms_replacement_fences_owed_clear() {
    let (_tmp, scratch) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    let register = |tx: &Transaction<'_>| {
        let opened = open(
            tx,
            &main_key(),
            &Origin::Start {
                source: Some("resume".into()),
            },
            &Facts {
                at: 100,
                harness: squeal_hooks::Harness::ClaudeCode,
            },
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
