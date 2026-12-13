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
use squeal_daemon::{context::*, ledger};
use squeal_hooks::Harness;
use squeal_hooks::header::Display;
use squeal_presence::Down;
use squeal_text::zone::UTC;
use squeal_worktree::WorktreeEnv;

fn env(root: &Path) -> WorktreeEnv {
    let root = root.canonicalize().unwrap();
    WorktreeEnv::new(
        root.clone(),
        root.clone(),
        root,
        "/usr/bin/git".into(),
        None,
        Default::default(),
    )
    .unwrap()
}
fn inputs(scratch: &Scratch, env: &WorktreeEnv, at: i64) -> External {
    External::acquire(
        scratch,
        env,
        at,
        None,
        Presence::down(Down::default()),
        Instant::now() + Duration::from_secs(3),
    )
    .unwrap()
}
#[test]
fn exact_resume_seed_survives_owner_and_later_revision_without_current_claims() {
    let (tmp, scratch, guard) = fixture();
    let env = env(tmp.path());
    let root = env.root().to_str().unwrap().to_owned();
    let writers = Writers::open(&scratch).unwrap();
    let id = write(&writers, move |tx| {
        let id = ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        tx.execute(
            "INSERT INTO revisions VALUES(?,1,1,NULL,0,'watch','[{\"path\":\"first.ts\"}]')",
            [&id],
        )?;
        tx.execute(
            "INSERT INTO test_file_keys VALUES(?,'app','x','K',1,NULL)",
            [&id],
        )?;
        tx.execute("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','test',0,1)",[])?;
        tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity,summary) VALUES(?,1,'fail','current','first failure')",[&id])?;
        Ok(id)
    });
    let external = inputs(&scratch, &env, 10);
    let pin = write(&writers, move |tx| {
        let key = Key::new(&id, "s", "main")?;
        let (facts, seed) = external.read(tx, &key, Harness::ClaudeCode)?;
        let opened = open(
            tx,
            &key,
            &Origin::Start {
                source: Some("resume".into()),
            },
            &facts,
        )?;
        seed.save(tx, &opened)?;
        Ok(opened.consumer)
    });
    writers.close().unwrap();
    drop(guard);
    let _next = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, move |tx| {
        let id = &pin.key().identity().worktree_id;
        tx.execute(
            "INSERT INTO revisions VALUES(?,2,2,NULL,0,'watch','[]')",
            [id],
        )?;
        tx.execute("DELETE FROM known_states", [])?;
        let owed = owed(tx, &pin)?.unwrap();
        assert!(!owed.primer);
        let msg = owed
            .seed
            .render(
                &Display {
                    zone: &UTC,
                    command: &"sq".into(),
                },
                None,
                None,
                10000,
            )
            .unwrap();
        let text = msg.as_str().unwrap();
        assert!(
            text.contains("registered at revision 1")
                && text.contains("first.ts")
                && text.contains("first failure"),
            "{text}"
        );
        assert!(
            text.contains("stale") && !text.contains("Known failures: 1"),
            "{text}"
        );
        assert!(apply(tx, &[owed.clear])?);
        forget(tx, &pin)?;
        Ok(())
    });
    writers.close().unwrap();
}

#[path = "context/news.rs"]
mod news;
