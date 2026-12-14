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
use squeal_keys::volatile::VtPattern;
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
        VtPattern::Node24_21,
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
        let recorded = owed.seed.recorded().unwrap();
        assert_eq!(recorded.known.len(), 1);
        assert_eq!(
            recorded.known[0].validity,
            squeal_text::detail::checks::Validity::Current
        );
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

#[test]
fn same_ms_replacement_keeps_trusted_changed_imports_at_seed_time() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let ext = inputs(&s, &e, 8);
    let root = e.root().to_str().unwrap().to_string();
    write(&w, move |tx| {
        let id = ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        let key = Key::new(&id, "s", "main")?;
        let start = Origin::Start {
            source: Some("resume".into()),
        };
        let (facts, seed) = ext.read(tx, &key, Harness::ClaudeCode)?;
        let old = open(tx, &key, &start, &facts)?;
        seed.save(tx, &old)?;
        tx.execute(
            r#"INSERT INTO revisions VALUES(?,1,5,NULL,0,'watch','[{"path":"import.ts"}]')"#,
            [&id],
        )?;
        tx.execute("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','test',0,1)",[])?;
        tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES(?,1,'fail','stale')",[&id])?;
        tx.execute(
            r#"INSERT INTO test_files VALUES('app','x','["import.ts"]',1,'static',2,?)"#,
            [&id],
        )?;
        tx.execute(
            "INSERT INTO file_hashes VALUES(?,'import.ts',0,0,1,1,'h')",
            [&id],
        )?;
        tx.execute(
            r#"INSERT INTO meta VALUES(?,'[{"project":"app","runner":"vitest"}]')"#,
            [format!("runners:{id}")],
        )?;
        let (facts, seed) = ext.read(tx, &key, Harness::ClaudeCode)?;
        let new = open(tx, &key, &start, &facts)?;
        forget(tx, &old.consumer)?;
        seed.save(tx, &new)?;
        forget(tx, &old.consumer)?;
        assert!(owed(tx, &old.consumer).is_err());
        tx.execute("UPDATE test_files SET updated_by='different'", [])?;
        let captured = owed(tx, &new.consumer)?.unwrap().seed;
        assert_eq!(captured.known[0].changes.as_ref().unwrap()[0], "import.ts");
        assert_eq!(captured.header.installed, Some(false));
        Ok(())
    });
    w.close().unwrap();
}

#[test]
fn external_inputs_require_a_real_scratch_root_time_budget_and_checked_head() {
    let (tmp, s, _guard) = fixture();
    let w = Writers::open(&s).unwrap();
    let e = env(tmp.path());
    let pid = std::process::id();
    let other = tempfile::tempdir().unwrap();
    let acquire = |env: &WorktreeEnv, end| {
        External::acquire(
            &s,
            env,
            8,
            Some(&squeal_hooks::Process::Identified {
                pid,
                start_time: 1,
                pid_namespace: "different".into(),
            }),
            Presence::down(Down::default()),
            VtPattern::Node22,
            end,
        )
    };
    assert!(acquire(&e, Instant::now()).is_err());
    let end = Instant::now() + Duration::from_secs(3);
    assert!(acquire(&env(other.path()), end).is_err());
    fs::write(tmp.path().join(".git/HEAD"), "a".repeat(40)).unwrap();
    let ext = acquire(&e, end).unwrap();
    let key = Key::new(ext.worktree(), "s", "main").unwrap();
    let (facts, _) = squeal_daemon::writer::snapshot(&s, StoreKind::Main, |tx| {
        ext.read(tx, &key, Harness::ClaudeCode)
    })
    .unwrap();
    assert!(facts.process.is_none());
    assert_eq!(facts.head.unwrap().as_str(), Some("a".repeat(40).as_str()));
    w.close().unwrap();
}

#[path = "context/recorded.rs"]
mod recorded;

#[path = "context/producer.rs"]
mod producer;
#[path = "results/fixture.rs"]
#[allow(dead_code)]
mod results_fixture;

#[path = "delivery/evidence.rs"]
mod evidence;
use evidence::snapshot_data;
