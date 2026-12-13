use squeal_daemon::{
    hook_presence::{Decision, Ensure, History},
    launch::ServerGuard,
    scratch::Scratch,
};
use squeal_presence::{DaemonView, Down, StartMark};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::Command,
    time::{Duration, Instant},
};

fn end() -> Instant {
    Instant::now() + Duration::from_secs(3)
}

#[test]
fn rowless_owner_seeds_only_the_header_and_checks_again_for_a_paid_edit() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap().join("work");
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("/bin/sh")
            .args(["-c", "umask 077; exec /usr/bin/git init -q"])
            .env_clear()
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .current_dir(&root)
            .status()
            .unwrap()
            .success()
    );
    let scratch = Scratch::initialize(&root).unwrap();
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
