//! 032-212. Pause a private operation *after* releasing lifetime. Never
//! retain admission while sending a report or waiting for the verdict.
use super::*;
use squeal_daemon::{
    launch::{Launch, ensure, with_private_entry},
    socket::{self, Request},
};
use std::{env, io::ErrorKind, process::Stdio};

const ROOT: &str = "SQUEAL_TEST_ADMISSION_ROOT";

fn until(by: Instant, mut done: impl FnMut() -> bool) {
    while !done() {
        assert!(Instant::now() < by);
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn holder() {
    let Some(path) = env::var_os(ROOT) else {
        return;
    };
    let root = Path::new(&path);
    let scratch = Scratch::open(root).unwrap();
    let id = layout::worktree_id_of_real_path(root.to_str().unwrap());
    let key = Key::new(&id, "s", "main").unwrap();
    let c = snapshot(&scratch, StoreKind::Main, |tx| key.resolve(tx))
        .unwrap()
        .unwrap();
    let (book, report) = with_private_entry(
        &scratch,
        end(),
        || false,
        |by| {
            assert!(by <= Instant::now() + Duration::from_secs(2));
            let (active, pin, report) = offer(&scratch, root, &c, by);
            let book = active.suspend(pin, report.clone()).unwrap();
            fs::write(root.join("entered"), []).unwrap();
            until(by, || root.join("resume").exists());
            (book, report)
        },
    )
    .unwrap();
    assert!(
        matches!(book.verdict(&report, true, 3, end(), |_, _, _, _| unreachable!()),
        Err(squeal_daemon::receipts::PrivateError::Io(e)) if e.kind() == ErrorKind::NotFound)
    );
}

fn hold(f: &Fixture) -> std::process::Child {
    let mut child = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "suspension::private::entry::holder",
            "--nocapture",
        ])
        .env_clear()
        .env(ROOT, &f.root)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    until(end(), || {
        assert!(child.try_wait().unwrap().is_none());
        f.root.join("entered").exists()
    });
    child
}

#[test]
fn death_releases_entry_even_with_an_orphan_witness() {
    let f = Fixture::new();
    let c = f.register("main");
    let mut child = hold(&f);
    let witness = f.scratch.socket().unwrap().with_extension("suspended");
    let mut attempts = 0;
    let cancelled = with_private_entry(
        &f.scratch,
        end(),
        || {
            attempts += 1;
            attempts > 1
        },
        |_| panic!("cancelled operation ran"),
    );
    assert_eq!(cancelled.unwrap_err().kind(), ErrorKind::Interrupted);
    // Admission cannot guarantee Slow's record in Fast's original 500 ms.
    let by = Instant::now() + Duration::from_millis(500);
    let late = with_private_entry(&f.scratch, by, || false, |_| panic!("late operation ran"));
    assert_eq!(late.unwrap_err().kind(), ErrorKind::TimedOut);
    assert!(Instant::now() >= by);
    child.kill().unwrap();
    assert!(!child.wait().unwrap().success());
    with_private_entry(
        &f.scratch,
        end(),
        || false,
        |_| {
            assert!(witness.exists());
            drop(ServerGuard::acquire(&f.scratch).unwrap());
            assert!(!witness.exists());
        },
    )
    .unwrap();
    assert!(f.owed(&c));
}

#[test]
fn launch_after_suspension_still_revokes_the_private_owner() {
    let f = Fixture::new();
    let c = f.register("main");
    let mut holder = hold(&f);
    let mut launch = Launch::new(Path::new(env!("CARGO_BIN_EXE_squeal-dev")));
    launch.args = vec!["serve-inherited".into(), f.root.clone().into()];
    launch.bus_address = Some("unix:path=/no-such-squeal-test-bus".into());
    let by = end();
    let ready = ensure(&f.scratch, &launch, by, socket::ping).unwrap();
    let hello = socket::ping(&f.scratch, by).unwrap();
    socket::call(&f.scratch, &hello, &Request::Shutdown, by)
        .unwrap()
        .unwrap();
    assert!(ready.launched.is_some());
    assert_eq!(hello.incarnation, ready.incarnation);
    until(by, || process::lifetime(&f.scratch).try_lock().is_ok());
    assert!(!f.scratch.socket().unwrap().exists());
    fs::write(f.root.join("resume"), []).unwrap();
    until(by, || holder.try_wait().unwrap().is_some());
    assert!(holder.wait().unwrap().success());
    assert!(f.owed(&c));
}

#[test]
fn an_execed_git_cannot_keep_admission_alive() {
    let f = Fixture::new();
    let mut git = with_private_entry(
        &f.scratch,
        end(),
        || false,
        |_| {
            Command::new("/bin/sh")
                .args(["-c", "umask 077; exec /usr/bin/git hash-object --stdin"])
                .env_clear()
                .env("GIT_NO_REPLACE_OBJECTS", "1")
                .current_dir(&f.root)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .unwrap()
        },
    )
    .unwrap();
    let result = with_private_entry(&f.scratch, end(), || false, |_| git.try_wait().unwrap());
    assert!(git.wait().unwrap().success());
    assert!(result.unwrap().is_none());
}

#[test]
fn cancellation_after_lock_releases_entry_and_an_ambiguous_result_is_not_replayed() {
    let f = Fixture::new();
    let mut checks = 0;
    let cancelled = with_private_entry(
        &f.scratch,
        end(),
        || {
            checks += 1;
            checks == 2
        },
        |_| panic!("cancelled after acquisition"),
    );
    assert_eq!(cancelled.unwrap_err().kind(), ErrorKind::Interrupted);
    let mut calls = 0;
    let lost = with_private_entry(
        &f.scratch,
        end(),
        || false,
        |_| {
            calls += 1;
            Err::<(), _>(ErrorKind::WouldBlock)
        },
    )
    .unwrap();
    assert_eq!(lost, Err(ErrorKind::WouldBlock));
    assert_eq!(calls, 1);
}
