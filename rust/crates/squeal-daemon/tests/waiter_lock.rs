use squeal_daemon::{
    consumers::{self, Key},
    scratch::Scratch,
    waiter_lock::{State, acquire, remove, state},
};
use squeal_store::layout::worktree_id_of_real_path;
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn git(root: &Path, args: &[&str]) {
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git \"$@\"", "git"])
            .args(args)
            .current_dir(root)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .status()
            .unwrap()
            .success()
    );
}

fn fixture() -> (tempfile::TempDir, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    (tmp, scratch)
}

fn key(root: &Path) -> Key {
    Key::new(
        &worktree_id_of_real_path(root.to_str().unwrap()),
        "s",
        "main",
    )
    .unwrap()
}

#[test]
fn grace_precedes_the_first_store_and_cleanup_spares_the_holder() {
    let (tmp, scratch) = fixture();
    let k = key(&tmp.path().canonicalize().unwrap());
    assert_eq!(state(&scratch, &k).unwrap(), State::Absent);
    let first = acquire(&scratch, &k).unwrap().unwrap();
    remove(&scratch, &k).unwrap();
    assert_eq!(state(&scratch, &k).unwrap(), State::Held);
    assert!(acquire(&scratch, &k).unwrap().is_none());
    first.release(false).unwrap();
    assert_eq!(state(&scratch, &k).unwrap(), State::Free);
    acquire(&scratch, &k)
        .unwrap()
        .unwrap()
        .release(true)
        .unwrap();
    assert_eq!(state(&scratch, &k).unwrap(), State::Absent);
    assert!(!consumers::has_store(&scratch).unwrap());
}
