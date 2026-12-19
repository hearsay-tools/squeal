use super::{User, row};
use squeal_daemon::{
    scratch::Scratch,
    socket::{self, Lifecycle, Request},
};
use std::{
    fs,
    os::unix::{fs::PermissionsExt, net::UnixListener},
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};

#[test]
fn sleep_removed_worktree_does_not_invent_a_socket_or_replay() {
    let user = User::new();
    let gone = user.home.join("removed");
    let gone = gone.to_str().unwrap();
    user.write(vec![row(gone, "command", "cmd:x", "cloud", true)]);
    let (_, err) = user.run(&["pools", "sleep", gone], 1);
    assert!(err.contains("not slept") && err.contains(gone), "{err}");
    assert!(!user.home.join("log").exists());
}

#[test]
fn sleep_uses_live_clone_before_legacy_and_polls_until_none() {
    let user = User::new();
    let root = Path::new(&user.root);
    fs::set_permissions(user.home.join("squeal"), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("git")
            .env_clear()
            .env("HOME", &user.home)
            .current_dir(root)
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success()
    );
    crate::daemon::seed(root, &user.home);
    let id = squeal_store::layout::worktree_id_for(root).unwrap();
    let legacy = UnixListener::bind(user.home.join(format!("squeal-{id}.sock"))).unwrap();
    legacy.set_nonblocking(true).unwrap();
    let mut child = user
        .command()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("XDG_STATE_HOME", user.home.join("daemon-state"))
        .args(["daemon", &user.root])
        .spawn()
        .unwrap();
    let by = Instant::now() + Duration::from_secs(8);
    let (layout, owner) = loop {
        if let Ok(layout) = Scratch::open_live_in(root, Some(user.home.clone()))
            && let Ok(owner) = socket::ping(&layout, by)
            && owner.lifecycle == Lifecycle::Ready
        {
            break (layout, owner);
        }
        if Instant::now() >= by || child.try_wait().unwrap().is_some() {
            let _ = child.kill();
            let _ = child.wait();
            panic!("clone did not start");
        }
        thread::sleep(Duration::from_millis(10));
    };
    user.write(vec![row(&user.root, "command", "cmd:x", "cloud", true)]);
    let output = user.command().args(["pools", "sleep"]).output().unwrap();
    socket::call(
        &layout,
        &owner,
        &Request::Shutdown,
        Instant::now() + Duration::from_secs(8),
    )
    .unwrap()
    .unwrap();
    assert!(child.wait().unwrap().success());
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        legacy.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(
        fs::read_to_string(user.home.join("log")).unwrap(),
        "sleep:x\n"
    );
}
