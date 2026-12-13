use squeal_daemon::{
    consumers::{self, Key},
    scratch::Scratch,
    waiter_lock::{State, acquire, remove, state},
};
use squeal_store::layout::worktree_id_of_real_path;
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

// Other fixture forks must not inherit a just-released flock before exec.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
    let _serial = SERIAL.lock().unwrap();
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

#[path = "waiter_lock/process.rs"]
mod process;

#[test]
fn untrusted_files_and_late_scratch_changes_never_admit_or_remove_a_waiter() {
    use squeal_keys::digest::sha256_hex;
    use std::os::unix::fs::symlink;
    let _serial = SERIAL.lock().unwrap();
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let wt = worktree_id_of_real_path(root.to_str().unwrap());
    let k = Key::new(&wt, "../session", "agent").unwrap();
    let digest = sha256_hex(&[
        scratch.clone_id().as_bytes(),
        b"\0",
        wt.as_bytes(),
        b"\0../session\0agent",
    ]);
    let path = scratch
        .socket()
        .unwrap()
        .with_file_name(format!("waiter-{digest}.lock"));
    // The repo fixture and private socket directory may be on different devices.
    let unrelated = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    let target = unrelated.path();
    let reject = || {
        assert!(acquire(&scratch, &k).is_err());
        assert!(state(&scratch, &k).is_err());
        assert!(remove(&scratch, &k).is_err());
        assert!(path.symlink_metadata().is_ok());
    };
    symlink(target, &path).unwrap();
    reject();
    fs::remove_file(&path).unwrap();
    fs::hard_link(target, &path).unwrap();
    reject();
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    reject();
    fs::remove_dir(&path).unwrap();
    fs::write(&path, b"").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    reject();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&path, b"other").unwrap();
    reject();
    assert_eq!(fs::read(&path).unwrap(), b"other");
    fs::remove_file(&path).unwrap();
    let lock = acquire(&scratch, &k).unwrap().unwrap();
    // Even a regular private replacement must not be deleted on release.
    fs::remove_file(&path).unwrap();
    let next = acquire(&scratch, &k).unwrap().unwrap();
    assert!(lock.release(true).is_err());
    assert_eq!(state(&scratch, &k).unwrap(), State::Held);
    next.release(true).unwrap();
    let lock = acquire(&scratch, &k).unwrap().unwrap();
    let unexpected = root.join(".git/squeal-dev/unexpected");
    fs::write(&unexpected, b"").unwrap();
    reject();
    assert!(lock.release(true).is_err());
    fs::remove_file(&unexpected).unwrap();
    remove(&scratch, &k).unwrap();
    assert!(!path.exists());
    assert!(!root.join(".git/squeal").exists());
    assert!(target.exists());
}

#[test]
fn late_cleanup_spares_the_successor_and_keys_include_session_and_agent() {
    let _serial = SERIAL.lock().unwrap();
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let k = key(&root);
    let wt = &k.identity().worktree_id;
    let peer = Key::new(wt, "sm", "ain").unwrap();
    let agent = Key::new(wt, "s", "child").unwrap();
    let original = acquire(&scratch, &k).unwrap().unwrap();
    let other = acquire(&scratch, &peer).unwrap().unwrap();
    let child = acquire(&scratch, &agent).unwrap().unwrap();
    original.release(false).unwrap();
    let replacement = acquire(&scratch, &k).unwrap().unwrap();
    remove(&scratch, &k).unwrap();
    assert_eq!(state(&scratch, &k).unwrap(), State::Held);
    replacement.release(true).unwrap();
    assert_eq!(state(&scratch, &peer).unwrap(), State::Held);
    assert_eq!(state(&scratch, &agent).unwrap(), State::Held);
    other.release(true).unwrap();
    child.release(true).unwrap();
}
