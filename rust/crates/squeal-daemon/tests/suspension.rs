use squeal_daemon::{launch::ServerGuard, scratch::Scratch};
use std::{
    fs,
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

// A fork in another test can inherit a lifetime descriptor until exec.
static SERIAL: Mutex<()> = Mutex::new(());

fn end() -> Instant {
    Instant::now() + Duration::from_secs(5)
}

struct Fixture {
    scratch: Scratch,
    root: PathBuf,
    _dir: tempfile::TempDir,
    _serial: MutexGuard<'static, ()>,
}

impl Fixture {
    fn new() -> Self {
        let serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            Command::new("sh")
                .args(["-c", "umask 077; exec git init -q"])
                .env_clear()
                .env("GIT_NO_REPLACE_OBJECTS", "1")
                .env("PATH", "/usr/bin:/bin")
                .current_dir(&root)
                .status()
                .unwrap()
                .success()
        );
        Self {
            scratch: Scratch::initialize(&root).unwrap(),
            root,
            _dir: dir,
            _serial: serial,
        }
    }
}

#[test]
fn foreground_does_not_follow_or_remove_a_foreign_witness() {
    let f = Fixture::new();
    let path = f.scratch.socket().unwrap().with_extension("suspended");
    std::os::unix::fs::symlink(f.scratch.lifetime_lock().unwrap(), &path).unwrap();
    let result = ServerGuard::acquire(&f.scratch);
    assert!(path.is_symlink());
    fs::remove_file(path).unwrap();
    assert!(result.is_err());
}

#[test]
fn no_foreign_content_or_alias_is_adopted() {
    let f = Fixture::new();
    let path = f.scratch.socket().unwrap().with_extension("suspended");
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&path)
        .unwrap();
    let magic = format!("squeal-dev:suspended:1:{}\n", f.scratch.clone_id());
    file.write_all(&vec![0; magic.len()]).unwrap();
    assert!(ServerGuard::acquire(&f.scratch).is_err());
    assert_eq!(fs::read(&path).unwrap(), vec![0; magic.len()]);
    fs::write(&path, magic).unwrap();
    let alias = path.with_extension("test-alias");
    fs::hard_link(&path, &alias).unwrap();
    assert!(ServerGuard::acquire(&f.scratch).is_err());
    fs::remove_file(alias).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(ServerGuard::acquire(&f.scratch).is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    drop(ServerGuard::acquire(&f.scratch).unwrap());
    assert!(!path.exists());
}

#[test]
fn launch_invalidates_before_even_a_failed_spawn() {
    use squeal_daemon::{launch, socket};
    let f = Fixture::new();
    let path = f.scratch.socket().unwrap().with_extension("suspended");
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&path)
        .unwrap();
    writeln!(file, "squeal-dev:suspended:1:{}", f.scratch.clone_id()).unwrap();
    let bad = launch::Launch::new(f.root.file_name().map(Path::new).unwrap());
    let err = launch::ensure(&f.scratch, &bad, end(), socket::ping).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    assert!(!path.exists());
}

#[cfg(feature = "daemon-allocator")]
#[path = "suspension/private.rs"]
mod private;
