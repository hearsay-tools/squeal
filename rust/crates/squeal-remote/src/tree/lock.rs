//! Shared host locks. Unlike the local registry, a tree has no acquisition
//! deadline: the setup or install beside us may still be running.
use crate::package_manager::remove;
use rustix::process::{Pid, test_kill_process};
use std::{
    fs::{self, File},
    hash::{BuildHasher, RandomState},
    io::{self, ErrorKind, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

const STALE: Duration = Duration::from_secs(10);

pub(super) fn nonce() -> String {
    format!("{:016x}", RandomState::new().hash_one(()))
}

/// The leading PID of a runs/ directory. EPERM is evidence of life too.
pub fn host_runs(name: &str) -> bool {
    let Some((pid, _)) = name.split_once('-') else {
        return false;
    };
    if !pid.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    match pid.parse::<i32>() {
        Ok(0) => true, // kill(0, 0) probes our own process group.
        Ok(n) => matches!(
            test_kill_process(Pid::from_raw(n).unwrap()),
            Ok(()) | Err(rustix::io::Errno::PERM)
        ),
        Err(_) => false,
    }
}

#[must_use]
pub struct Guard {
    path: PathBuf,
    owner: String,
}
impl Drop for Guard {
    fn drop(&mut self) {
        if fs::read(&self.path).is_ok_and(|s| s == self.owner.as_bytes()) {
            // A concurrent remover wins; a dead publisher can be reclaimed.
            let _ = fs::remove_file(&self.path);
        }
    }
}
fn create(path: &Path) -> io::Result<File> {
    File::options()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)
}
fn publish(at: &Path, owner: &str) -> io::Result<()> {
    let tmp = at.with_added_extension(owner.trim_end().replace(' ', "."));
    let mut f = create(&tmp)?;
    let result = f
        .write_all(owner.as_bytes())
        .and_then(|_| fs::hard_link(&tmp, at));
    let _ = fs::remove_file(tmp);
    match result {
        Err(e)
            if e.raw_os_error() == Some(libc::ENOTSUP)
                || matches!(
                    e.raw_os_error(),
                    Some(libc::EPERM | libc::EOPNOTSUPP | libc::ENOSYS)
                ) =>
        {
            // Filesystems without hard links publish in two steps.
            create(at)?.write_all(owner.as_bytes())
        }
        other => other,
    }
}
fn old(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .is_ok_and(|t| t.elapsed().is_ok_and(|age| age > STALE))
}
fn stale(path: &Path, text: &[u8]) -> bool {
    if let Ok(s) = std::str::from_utf8(text)
        && let Some((pid, token)) = s.strip_suffix('\n').and_then(|s| s.split_once(' '))
        && !pid.is_empty()
        && pid.bytes().all(|b| b.is_ascii_digit())
        && !token.is_empty()
        && !token.contains(char::is_whitespace)
    {
        return !host_runs(&format!("{pid}-"));
    }
    old(path)
}
fn read(path: &Path) -> Option<Vec<u8>> {
    match fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(_) => Some(vec![]),
    }
}
fn takeover(path: &Path) -> io::Result<bool> {
    let Some(owner) = read(path) else {
        return Ok(true);
    };
    if !stale(path, &owner) {
        return Ok(false);
    }
    let breaker = path.with_added_extension("break");
    match create(&breaker) {
        Ok(_) => (),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            if old(&breaker) {
                let _ = fs::remove_file(breaker);
            }
            return Ok(false);
        }
        Err(e) => return Err(e),
    }
    // Another waiter could have broken the dead owner's lock and published
    // its own between our read and our acquiring the breaker.
    let result = if read(path).as_ref() == Some(&owner) && stale(path, &owner) {
        remove(path).map(|()| true)
    } else {
        Ok(false)
    };
    let _ = fs::remove_file(breaker);
    result
}

pub fn locked(path: &Path) -> io::Result<Guard> {
    let owner = format!("{} {}\n", std::process::id(), nonce());
    loop {
        match publish(path, &owner) {
            Ok(()) => {
                return Ok(Guard {
                    path: path.into(),
                    owner,
                });
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e),
        }
        if !takeover(path)? {
            thread::sleep(Duration::from_millis(100));
        }
    }
}
