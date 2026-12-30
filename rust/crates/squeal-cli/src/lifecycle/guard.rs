//! A hook checks only `stopping`, without waiting. The retry permit is
//! private to explicit starts and stops, not part of hook admission.
use super::{Instant, POLL, Repo, Result, SOCKET};
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, FileExt, MetadataExt, OpenOptionsExt},
};

fn open(repo: &Repo, ext: &str) -> Result<fs::File> {
    let path = repo.lock().with_extension(ext);
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path.parent().unwrap())?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)?;
    let m = lock.metadata()?;
    if !m.is_file()
        || m.nlink() != 1
        || m.mode() & 0o7777 != 0o600
        || m.uid() != rustix::process::geteuid().as_raw()
    {
        return Err("unsafe stop lock".into());
    }
    Ok(lock)
}

fn wait(
    repo: &Repo,
    lock: &fs::File,
    acquire: fn(&fs::File) -> std::result::Result<(), fs::TryLockError>,
    end: Instant,
) -> Result<()> {
    loop {
        match acquire(lock) {
            Ok(()) => return Ok(()),
            Err(fs::TryLockError::WouldBlock) if Instant::now() < end => std::thread::sleep(POLL),
            Err(e) => return Err(format!("cannot hold {}: {e}", repo.root.display()).into()),
        }
    }
}

/// A hard stop excludes new hook registrations before it even reads the
/// tree. Only the open descriptor holds them back: SIGKILL frees it too.
pub(super) fn holding(repo: &Repo) -> Result<Option<fs::File>> {
    if !repo.dir.join("store.sqlite").try_exists()?
        && !repo.root.join("squeal.config.json").is_file()
    {
        return Ok(None);
    }
    let lock = open(repo, "sqlite.stopping")?;
    if lock.metadata()?.len() != 0 {
        return Err("unsafe stop lock".into());
    }
    wait(repo, &lock, fs::File::try_lock, Instant::now() + SOCKET)?;
    Ok(Some(lock))
}

const PERMIT: &str = "sqlite.retry";

/// The stop holds `stopping`. Arm only if no explicit start is in flight.
/// Keep the descriptor, not the lock. A later stop must arm for itself.
pub(super) fn arm(repo: &Repo) -> Result<fs::File> {
    let file = open(repo, PERMIT)?;
    file.try_lock()?;
    let mut previous = [0; 2];
    match file.read_at(&mut previous, 0)? {
        0 => (),
        1 if matches!(previous[0], b'0' | b'1') => (),
        _ => return Err("invalid stop permit".into()),
    }
    file.write_all_at(b"1", 0)?;
    file.unlock()?;
    Ok(file)
}

/// Before launch or Register, revoke even if killed before `served`.
/// Concurrent starts share the lock through their final registration check.
pub(super) fn starting(repo: &Repo, end: Instant) -> Result<fs::File> {
    let file = open(repo, PERMIT)?;
    wait(repo, &file, fs::File::try_lock_shared, end)?;
    file.write_all_at(b"0", 0)?;
    file.sync_data()?;
    Ok(file)
}

/// Keep the exclusive lock through the pinned Unregister: no new explicit
/// start can join the replacement between this check and its retirement.
pub(super) fn allows(repo: &Repo, file: &fs::File) -> bool {
    if file.try_lock().is_err() {
        return false;
    }
    let path = repo.lock().with_extension(PERMIT);
    let (Ok(named), Ok(opened)) = (path.symlink_metadata(), file.metadata()) else {
        return false;
    };
    let mut bytes = [0; 1];
    (named.dev(), named.ino()) == (opened.dev(), opened.ino())
        && named.nlink() == 1
        && named.mode() & 0o7777 == 0o600
        && named.len() == 1
        && file.read_exact_at(&mut bytes, 0).is_ok()
        && bytes[0] == b'1'
}
