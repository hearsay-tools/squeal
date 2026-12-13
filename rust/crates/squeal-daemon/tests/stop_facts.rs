use squeal_daemon::{launch::ServerGuard, scratch::Scratch, stop_facts, writer::Writers};
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

fn fixture() -> (
    tempfile::TempDir,
    Scratch,
    ServerGuard,
    Writers,
    WorktreeEnv,
) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    git(&root, &["init", "-q"]);
    git(
        &root,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-qm",
            "start",
            "--allow-empty",
        ],
    );
    let scratch = Scratch::initialize(&root).unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let env = WorktreeEnv::new(
        root.clone(),
        root.clone(),
        root,
        "/usr/bin/git".into(),
        None,
        Default::default(),
    )
    .unwrap();
    (tmp, scratch, guard, writers, env)
}
fn git(root: &Path, args: &[&str]) {
    assert!(
        Command::new("/bin/sh")
            .args(["-c", "umask 077; exec /usr/bin/git \"$@\"", "git"])
            .args(args)
            .current_dir(root)
            .env_clear()
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .status()
            .unwrap()
            .success()
    );
}
fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(3)
}
#[test]
fn only_clean_status_including_untracked_proves_head() {
    let (_tmp, s, _guard, w, e) = fixture();
    assert!(stop_facts::clean_head(&s, &e, deadline()).is_some());
    assert!(stop_facts::clean_head(&s, &e, Instant::now()).is_none());
    fs::write(e.root().join("untracked"), "x").unwrap();
    assert!(stop_facts::clean_head(&s, &e, deadline()).is_none());
    w.close().unwrap();
}

#[test]
fn a_stalled_git_child_cannot_extend_the_call() {
    let (_tmp, s, _guard, w, e) = fixture();
    let root = e.root().to_path_buf();
    let git = root.join("stall");
    fs::write(&git, "#!/bin/sh\numask >child-mask\nexec /bin/sleep 3\n").unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o700)).unwrap();
    let env = WorktreeEnv::new(
        root.clone(),
        root.clone(),
        root.clone(),
        git,
        None,
        Default::default(),
    )
    .unwrap();
    let start = Instant::now();
    assert!(stop_facts::clean_head(&s, &env, start + Duration::from_millis(250)).is_none());
    assert!(start.elapsed() < Duration::from_secs(2));
    assert_eq!(
        fs::read_to_string(root.join("child-mask")).unwrap().trim(),
        "0077"
    );
    w.close().unwrap();
}

use rusqlite::{Result, Transaction};
use squeal_daemon::{
    consumers::{self, Change, Key, Pin},
    context::{External, Presence},
    ledger,
    lifecycle::Sides,
    test_news,
    writer::{self, Completion, Job, Priority, Writer},
};
use squeal_hooks::{Harness, Origin, news::TempRoots, stop};
use squeal_keys::volatile::VtPattern;
use squeal_presence::Down;
use squeal_store::StoreKind;
use stop_facts::{Inputs, Policy};

fn commit<T: Send + 'static>(writer: &Writer, job: Job<T>) -> T {
    let mut ticket = writer.submit(job).unwrap();
    let end = deadline();
    loop {
        match ticket.poll() {
            Some(Completion::Committed(v)) => return v,
            Some(Completion::RolledBack { error, .. } | Completion::Ambiguous(error)) => {
                panic!("commit failed: {error}")
            }
            None => {
                assert!(Instant::now() < end);
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}
fn write<T: Send + 'static>(
    w: &Writers,
    f: impl Fn(&Transaction<'_>) -> Result<T> + Send + 'static,
) -> T {
    commit(
        &w.writer(StoreKind::Main),
        Job::new("root", Priority::Edit, f),
    )
}
fn external(s: &Scratch, e: &WorktreeEnv) -> External {
    External::acquire(
        s,
        e,
        50,
        None,
        Presence::down(Down::default()),
        VtPattern::Node24_21,
        deadline(),
    )
    .unwrap()
}
fn register(w: &Writers, e: &WorktreeEnv) -> Pin {
    let root = e.root().to_str().unwrap().to_owned();
    write(w, move |tx| {
        let id = ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        let key = Key::new(&id, "s", "main")?;
        Ok(consumers::open(
            tx,
            &key,
            &Origin::Start { source: None },
            &consumers::Facts::new(1, Harness::Codex),
        )?
        .consumer)
    })
}
#[test]
fn unscanned_start_extends_the_bound_not_the_edit_revision_and_stale_turns_are_rejected() {
    let (_tmp, s, _guard, w, e) = fixture();
    let pin = register(&w, &e);
    let ext = external(&s, &e);
    let policy = Policy::read(
        &e,
        &ext,
        &Sides {
            code: None,
            lint: false,
            not_measured: vec![],
        },
    )
    .unwrap();
    write(&w, move |tx| {
        let id = ext.worktree();
        tx.execute(
            "UPDATE meta SET value=? WHERE key=?",
            (
                r#"{"s\nmain":{"since":0,"gaps":[[1,2]]}}"#,
                format!("revision-registered:{id}"),
            ),
        )?;
        for (i, t) in [(1, "start"), (2, "watch"), (3, "start")] {
            tx.execute(
                "INSERT INTO revisions VALUES(?,?,5,NULL,0,?,'[]')",
                (id, i, t),
            )?;
        }
        assert!(consumers::apply(
            tx,
            &[pin.patch(tx, Change::StopWait(Harness::ClaudeCode))?]
        )?);
        let wrong = history(tx, &pin, &ext, &policy)?;
        assert!(!wrong.fast.recorded);
        assert!(consumers::apply(
            tx,
            &[pin.patch(tx, Change::StopWait(Harness::Codex))?]
        )?);
        assert!(!wrong.guard.revalidate(tx, &ext)?);
        let facts = history(tx, &pin, &ext, &policy)?;
        assert!(facts.fast.recorded);
        assert_eq!(facts.view(None).edits.since, Some(0));
        let r = facts.code_bound().unwrap();
        assert_eq!((r.since, &r.gaps), (1., &vec![(1., 3.)]));
        assert!(facts.guard.revalidate(tx, &ext)?);
        assert!(consumers::apply(
            tx,
            &[pin.patch(
                tx,
                Change::Turn(consumers::Turn {
                    idle: None,
                    holds: 2
                })
            )?]
        )?);
        assert!(!facts.guard.revalidate(tx, &ext)?);
        let new = history(tx, &pin, &ext, &policy)?;
        assert_eq!(new.view(None).holds, 2);
        let next = consumers::open(
            tx,
            pin.key(),
            &Origin::Start { source: None },
            &consumers::Facts::new(1, Harness::Codex),
        )?
        .consumer;
        assert_eq!(pin.registered_at(), next.registered_at());
        assert!(!new.guard.revalidate(tx, &ext)?);
        assert!(!history(tx, &next, &ext, &policy)?.fast.recorded);
        Ok(())
    });
    w.close().unwrap();
}
fn history<'a>(
    tx: &Transaction<'_>,
    pin: &Pin,
    ext: &External,
    policy: &'a Policy,
) -> Result<stop_facts::Facts<'a>> {
    let status = ext.status(tx, pin, None)?;
    let tests = test_news::read(tx, pin, 50, None)?;
    stop_facts::read(
        tx,
        policy,
        Inputs {
            pin,
            turn: 7,
            harness: Harness::Codex,
            endpoint: false,
            external: ext,
            status: &status,
            tests: &tests,
            roots: &TempRoots::new::<&str>(&[]),
            engine: None,
        },
    )
}
#[path = "stop_facts/sides.rs"]
mod sides;
use squeal_daemon as daemon;
#[path = "registration/fixture.rs"]
#[allow(dead_code)]
mod engine_fixture;
#[path = "stop_facts/live.rs"]
mod live;

#[path = "stop_facts/turn.rs"]
mod turn;
