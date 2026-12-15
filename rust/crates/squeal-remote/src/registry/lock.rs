//! The two-word owner line and `.break` interoperate with older writers. Include a
//! start tick inside the opaque token so PID reuse doesn't strand a dead writer's lock.
//! A legacy token or unavailable start time cannot distinguish PID reuse. Never break
//! such a lock by age. If it persists, stop all writers sharing the registry and verify
//! the lock is abandoned before removing only the named lock, not the registry.
use squeal_presence::{Probes, System};
use std::{
    fs::{self, File, OpenOptions},
    hash::{BuildHasher, RandomState},
    io::{self, ErrorKind, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub const LOCK_WAIT_MS: u64 = 10_000;
const STALE: Duration = Duration::from_secs(30);

pub(super) fn unique() -> String {
    format!(
        "{}.{:x}",
        std::process::id(),
        RandomState::new().hash_one(())
    )
}
pub(super) fn create(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}
pub(super) struct Temporary(pub PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        // Best effort after failure or rename.
        let _ = fs::remove_file(&self.0);
    }
}

pub struct Guard {
    path: PathBuf,
    owner: String,
}
impl Drop for Guard {
    fn drop(&mut self) {
        if fs::read(&self.path).is_ok_and(|s| s == self.owner.as_bytes()) {
            let _ = fs::remove_file(&self.path); // a subsequent writer can reclaim a dead owner's lock
        }
    }
}
fn publish(path: &Path, owner: &str) -> io::Result<()> {
    let tmp = path.with_added_extension(unique());
    let mut f = create(&tmp).map_err(|e| {
        if e.raw_os_error() != Some(libc::EACCES) {
            return e;
        }
        let message = squeal_policy::node_error(&e, "open", &tmp);
        io::Error::new(e.kind(), message.trim_start_matches("Error: ").to_owned())
    })?;
    let tmp = Temporary(tmp);
    f.write_all(owner.as_bytes())?;
    match fs::hard_link(&tmp.0, path) {
        Err(e)
            if e.raw_os_error() == Some(libc::ENOTSUP)
                || matches!(
                    e.raw_os_error(),
                    Some(libc::EPERM | libc::EOPNOTSUPP | libc::ENOSYS)
                ) =>
        {
            // No hard links: an empty file must count as busy until stale.
            let mut f = create(path)?;
            if let Err(e) = f.write_all(owner.as_bytes()) {
                let _ = fs::remove_file(path);
                return Err(e);
            }
            Ok(())
        }
        result => result,
    }
}
enum Owner {
    Malformed,
    Gone,
    Live,
    Unverifiable(i32),
}
fn owner(text: &[u8]) -> Owner {
    let Some((pid, token)) = std::str::from_utf8(text)
        .ok()
        .and_then(|s| s.strip_suffix('\n'))
        .and_then(|s| s.split_once(' '))
    else {
        return Owner::Malformed;
    };
    if token.is_empty()
        || token.contains(char::is_whitespace)
        || pid.is_empty()
        || !pid.bytes().all(|b| b.is_ascii_digit())
    {
        return Owner::Malformed;
    }
    let Ok(pid) = pid.parse::<i32>() else {
        return Owner::Gone;
    };
    if pid == 0 || !System.reaches(pid) {
        return Owner::Gone;
    }
    // Never evict a confirmed live writer on age alone.
    let Some(start) = token
        .strip_prefix("rs:")
        .and_then(|s| s.split_once(':'))
        .and_then(|(n, _)| n.parse::<u64>().ok())
    else {
        return Owner::Unverifiable(pid);
    };
    match System.life(pid as u64).filter(|p| p.start.is_finite()) {
        None => Owner::Unverifiable(pid),
        Some(p) if p.start as u64 == start => Owner::Live,
        Some(_) => Owner::Gone,
    }
}
fn timeout(path: &Path) -> io::Error {
    let detail = match fs::read(path).map(|text| owner(&text)) {
        Ok(Owner::Unverifiable(pid)) => format!(
            "ownership unverifiable (PID {pid} has no verified start); stop all writers and confirm abandonment before removing this lock"
        ),
        Ok(Owner::Live) => "held by another writer".into(),
        _ => "lock unavailable".into(),
    };
    io::Error::new(ErrorKind::TimedOut, format!("{}: {detail}", path.display()))
}
fn old(file: &File) -> io::Result<bool> {
    Ok(file
        .metadata()?
        .modified()?
        .elapsed()
        .is_ok_and(|age| age > STALE))
}
fn unchanged(file: &File, path: &Path) -> io::Result<bool> {
    let a = file.metadata()?;
    match fs::symlink_metadata(path) {
        Ok(b) => Ok((a.dev(), a.ino()) == (b.dev(), b.ino())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}
fn takeover(path: &Path) -> io::Result<bool> {
    let file = File::open(path)?;
    let text = fs::read(path)?;
    match owner(&text) {
        Owner::Gone => (),
        Owner::Malformed if old(&file)? => (),
        _ => return Ok(false),
    }
    let breaker = path.with_added_extension("break");
    let _breaker = match create(&breaker) {
        Ok(f) => {
            let cleanup = Temporary(breaker);
            f.try_lock()?;
            (cleanup, f)
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            let f = File::open(&breaker)?;
            if old(&f)? && f.try_lock().is_ok() && unchanged(&f, &breaker)? {
                fs::remove_file(breaker)?;
            }
            return Ok(false);
        }
        Err(e) => return Err(e),
    };
    if unchanged(&file, path)? && fs::read(path)? == text {
        fs::remove_file(path)?;
        return Ok(true);
    }
    Ok(false)
}
/// Non-blocking, for callers that arrange their own retry timer.
pub fn try_lock(path: &Path) -> io::Result<Option<Guard>> {
    let pid = std::process::id();
    let start = System
        .life(pid.into())
        .map(|p| p.start.to_string())
        .unwrap_or_default();
    let owner = format!("{pid} rs:{start}:{}\n", unique());
    for first in [true, false] {
        match publish(path, &owner) {
            Ok(()) => {
                return Ok(Some(Guard {
                    path: path.into(),
                    owner,
                }));
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        if !first {
            break;
        }
        match takeover(path) {
            Ok(false) => break,
            Ok(true) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}
pub fn locked(path: &Path, wait: Duration, cancelled: Option<&AtomicBool>) -> io::Result<Guard> {
    let start = Instant::now();
    loop {
        if cancelled.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            return Err(io::Error::new(
                ErrorKind::Interrupted,
                "registry edit aborted",
            ));
        }
        if let Some(guard) = try_lock(path)? {
            return Ok(guard);
        }
        if start.elapsed() >= wait {
            return Err(timeout(path));
        }
        std::thread::sleep(Duration::from_millis(5).min(wait.saturating_sub(start.elapsed())));
    }
}
