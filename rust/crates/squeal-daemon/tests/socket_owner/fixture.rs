use squeal_daemon::{scratch::Scratch, socket::*};
use std::fs::{self, File};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::process::Command;
use std::time::{Duration, Instant};

pub(super) fn initialized() -> (tempfile::TempDir, Scratch) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git init -q"])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .current_dir(&root)
            .status()
            .unwrap()
            .success()
    );
    let scratch = Scratch::initialize(&root).unwrap();
    (tmp, scratch)
}

pub(super) fn fixture() -> (tempfile::TempDir, Scratch, File) {
    let (tmp, scratch) = initialized();
    let lock = File::options()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(scratch.lifetime_lock().unwrap())
        .unwrap();
    lock.try_lock().unwrap();
    (tmp, scratch, lock)
}

pub(super) fn soon() -> Instant {
    Instant::now() + Duration::from_secs(1)
}

pub(super) struct Stub;
impl Handler for Stub {
    fn handle(&self, _: Request, _: Instant) -> Reply {
        Err(Refusal::Failed)
    }
}
