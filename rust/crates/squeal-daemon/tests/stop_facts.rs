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
