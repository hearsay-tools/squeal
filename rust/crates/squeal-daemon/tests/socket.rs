use squeal_daemon::{VERSION, scratch::Scratch, socket::*};
use std::fs::{self, File};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn fixture() -> (tempfile::TempDir, Scratch, File) {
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
    let lock = File::options()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(scratch.lifetime_lock().unwrap())
        .unwrap();
    lock.try_lock().unwrap();
    (tmp, scratch, lock)
}

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(1)
}
struct Stub;
impl Handler for Stub {}

#[test]
fn only_the_owner_replaces_stale_sockets_and_cleans_up_its_own() {
    let (_tmp, scratch, lock) = fixture();
    let path = scratch.socket().unwrap();
    let stale = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let serve = |file| Server::bind(&scratch, file, Arc::new(Stub));
    assert!(serve(&lock).is_err());
    drop(stale);
    let other = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(scratch.lifetime_lock().unwrap())
        .unwrap();
    assert!(serve(&other).is_err());
    let server = serve(&lock).unwrap();
    let first = ping(&scratch, soon()).unwrap();
    assert_eq!(first.lifecycle, Lifecycle::Starting);
    assert_eq!(first.clone_id, scratch.clone_id());
    assert_eq!(first.version, VERSION);
    server.ready();
    assert_eq!(ping(&scratch, soon()).unwrap().lifecycle, Lifecycle::Ready);
    server.stopping();
    assert_eq!(
        ping(&scratch, soon()).unwrap().lifecycle,
        Lifecycle::Stopping
    );
    server.close().unwrap();
    assert!(!path.exists());
    assert!(other.try_lock().is_err());
    let next = serve(&lock).unwrap();
    assert_ne!(
        ping(&scratch, soon()).unwrap().incarnation,
        first.incarnation
    );
    fs::remove_file(&path).unwrap();
    let _replacement = UnixListener::bind(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(next.close().is_err());
    assert!(UnixStream::connect(scratch.socket().unwrap()).is_ok());
    fs::remove_file(path).unwrap();
}
