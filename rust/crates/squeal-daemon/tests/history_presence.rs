use squeal_daemon::{
    hook_presence::{Decision, Ensure, History},
    launch::ServerGuard,
    ledger,
    scratch::Scratch,
    socket::Settings,
    writer::{Completion, Job, Priority, Writers},
};
use squeal_keys::{digest::sha256_hex, files::worktree_id};
use squeal_presence::{DaemonView, Down, StartMark};
use squeal_store::StoreKind;
use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

fn end() -> Instant {
    Instant::now() + Duration::from_secs(3)
}

fn git(root: &Path, args: &[&str]) {
    assert!(Command::new("/bin/sh")
        .args(["-c", "umask 077; exec /usr/bin/git -c user.email=test@example.com -c user.name=test \"$@\"", "git"])
        .args(args).env_clear().env("GIT_NO_REPLACE_OBJECTS", "1").current_dir(root)
        .status().unwrap().success());
}

fn fixture() -> (tempfile::TempDir, Scratch, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap().join("work");
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    (dir, scratch, root)
}

fn settings(root: &Path) -> Settings {
    Settings {
        root: root.into(),
        home: root.parent().unwrap().into(),
        git: "/usr/bin/git".into(),
        node: "/missing/node".into(),
        bundle: "/missing/bundle".into(),
        env: [
            ("PATH".into(), "/usr/bin:/bin".into()),
            ("TMPDIR".into(), "/untrusted".into()),
        ]
        .into(),
    }
}

fn write<T: Send + 'static>(
    writers: &Writers,
    run: impl Fn(&rusqlite::Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
) -> T {
    let mut ticket = writers
        .writer(StoreKind::Main)
        .submit(Job::new("fixture", Priority::Edit, run))
        .unwrap();
    let by = end();
    loop {
        match ticket.poll() {
            Some(Completion::Committed(v)) => return v,
            Some(Completion::Ambiguous(e) | Completion::RolledBack { error: e, .. }) => {
                panic!("{e}")
            }
            None => {
                assert!(Instant::now() < by);
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

fn mark(s: &Scratch, root: &Path, raw: &str) -> PathBuf {
    let digest = sha256_hex(&[
        s.clone_id().as_bytes(),
        b"\0",
        worktree_id(root.to_str().unwrap()).as_bytes(),
    ]);
    let path = s
        .socket()
        .unwrap()
        .with_file_name(format!("stop-{digest}.json"));
    let tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    fs::write(tmp.path(), raw).unwrap();
    tmp.persist(&path).unwrap();
    path
}

#[path = "history_presence/registration.rs"]
mod registration;
#[path = "history_presence/git.rs"]
mod scoped;

#[test]
fn rowless_owner_seeds_only_the_header_and_checks_again_for_a_paid_edit() {
    let (_dir, scratch, root) = fixture();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let history = History::private(&scratch, &root, &guard, 10, end()).unwrap();
    assert_eq!(history.decision(), Decision::Open);
    let seed = history.seed().unwrap();
    let DaemonView::Down(header) = seed.header else {
        panic!()
    };
    assert_eq!(header.starting.unwrap().mark, StartMark::Spawn);
    assert_eq!(seed.news, DaemonView::Down(Down::default()));
    assert_eq!(seed.edit_down, None);
    assert_eq!(
        history
            .after(11, Ensure::Unavailable, true)
            .unwrap()
            .edit_down,
        Some(Down::default())
    );
    assert_eq!(
        history
            .after(11, Ensure::Unavailable, false)
            .unwrap()
            .edit_down,
        None
    );
}

const UNTIL: &str = r#"{"at":5,"tree":null,"untilStart":true}"#;

#[test]
fn stop_or_unreadable_replacement_invalidates_warning_even_with_prior_grace() {
    let (_dir, s, root) = fixture();
    let guard = ServerGuard::acquire(&s).unwrap();
    let observe = || History::private(&s, &root, &guard, 10, end());
    let old = observe().unwrap();
    let _seed = old.seed().unwrap();
    let path = mark(&s, &root, UNTIL);
    assert!(old.after(11, Ensure::Unavailable, true).is_err());
    assert!(old.recheck(11).is_err());
    let stopped = observe().unwrap();
    assert_eq!(stopped.decision(), Decision::Stopped { until_start: true });
    let view = stopped.after(11, Ensure::Skipped, true).unwrap();
    assert_eq!(view.edit_down, None);
    assert_eq!(
        view.header,
        DaemonView::Down(Down {
            stopped: true,
            until_start: true,
            ..Down::default()
        })
    );
    mark(&s, &root, UNTIL);
    assert!(stopped.recheck(11).is_err());
    fs::remove_file(&path).unwrap();
    let again = observe().unwrap();
    mark(&s, &root, "{bad");
    assert!(again.after(11, Ensure::Unavailable, true).is_err());
    assert!(observe().is_err());
    fs::remove_file(path).unwrap();
}

#[test]
fn retained_heartbeat_differs_from_fresh_and_expired_record_without_implying_death() {
    let (_dir, s, root) = fixture();
    let guard = ServerGuard::acquire(&s).unwrap();
    let writers = Writers::open(&s).unwrap();
    let name = root.to_str().unwrap().to_string();
    let socket = s.socket().unwrap().to_str().unwrap().to_string();
    write(&writers, move |tx| {
        ledger::register(tx, &name, &format!("{name}/.git"), true, 1)?;
        tx.execute("UPDATE worktrees SET daemon_socket=?,daemon_version='1',daemon_started_at=2,daemon_heartbeat_at=4,daemon_heartbeat_interval_ms=3",[&socket])
    });
    let observe = |at| History::private(&s, &root, &guard, at, end());
    let fresh = observe(10).unwrap();
    assert_eq!(fresh.decision(), Decision::Fresh);
    assert!(fresh.seed().is_err());
    assert!(fresh.after(10, Ensure::Unavailable, true).is_err());
    assert!(fresh.recheck(11).is_err());
    let late = observe(11).unwrap();
    let shown = late.after(13, Ensure::Unavailable, true).unwrap();
    let expected = |age| Down {
        since: Some(4),
        heartbeat_late: Some(age),
        ..Down::default()
    };
    assert_eq!(shown.header, DaemonView::Down(expected(7.)));
    assert_eq!(shown.edit_down, Some(expected(9.)));
    let sql = late.main_guard().unwrap();
    write(&writers, move |tx| {
        assert!(sql.revalidate(tx)?);
        tx.execute(
            "UPDATE worktrees SET daemon_socket=NULL,daemon_heartbeat_interval_ms=NULL",
            [],
        )?;
        assert!(!sql.revalidate(tx)?);
        Ok(())
    });
    assert!(late.recheck(13).is_err());
    let retained = observe(11).unwrap();
    let view = retained.after(11, Ensure::Skipped, false).unwrap();
    assert_eq!(
        view.header,
        DaemonView::Down(Down {
            since: Some(4),
            ..Down::default()
        })
    );
    let mark_path = mark(&s, &root, UNTIL);
    assert!(retained.after(12, Ensure::Unavailable, true).is_err());
    assert_eq!(
        observe(12).unwrap().decision(),
        Decision::Stopped { until_start: true }
    );
    fs::remove_file(mark_path).unwrap();
    write(&writers, |tx| {
        tx.execute("UPDATE worktrees SET daemon_heartbeat_at=NULL", [])
    });
    assert!(observe(12).is_err());
    writers.close().unwrap();
}

#[test]
fn linked_peer_is_not_a_heartbeat_and_lost_admission_is_not_an_outage() {
    use std::cell::Cell;
    let (_dir, s, main) = fixture();
    git(&main, &["commit", "--allow-empty", "-qm", "first"]);
    let linked = main.parent().unwrap().join("linked");
    git(
        &main,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            linked.to_str().unwrap(),
        ],
    );
    let _guard = ServerGuard::acquire(&s).unwrap();
    let writers = Writers::open(&s).unwrap();
    let peer = main.to_str().unwrap().to_string();
    let socket = s.socket().unwrap().to_str().unwrap().to_string();
    write(&writers, move |tx| {
        ledger::register(tx, &peer, &format!("{peer}/.git"), true, 1)?;
        tx.execute("UPDATE worktrees SET daemon_socket=?,daemon_version='1',daemon_started_at=1,daemon_heartbeat_at=10,daemon_heartbeat_interval_ms=3",[&socket])
    });
    let epoch = Cell::new(1);
    let pinned = |scratch: &Scratch, root: &Path| {
        if scratch.clone_id() != s.clone_id()
            || linked.as_os_str() != root.as_os_str()
            || epoch.get() != 1
        {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        Ok(())
    };
    assert!(History::peer(&s, &main, &pinned, 10, end()).is_err());
    let history = History::peer(&s, &linked, &pinned, 10, end()).unwrap();
    assert_eq!(history.decision(), Decision::Open);
    assert_eq!(
        history.after(10, Ensure::Skipped, false).unwrap().header,
        DaemonView::Down(Down::default())
    );
    epoch.set(2);
    assert!(history.after(11, Ensure::Unavailable, true).is_err());
    assert!(history.seed().is_err());
    let crossed = Cell::new(false);
    let retire = |_: &Scratch, _: &Path| {
        if crossed.replace(true) {
            Err(io::ErrorKind::WouldBlock.into())
        } else {
            Ok(())
        }
    };
    assert!(History::peer(&s, &linked, &retire, 10, end()).is_err());
    writers.close().unwrap();
}
