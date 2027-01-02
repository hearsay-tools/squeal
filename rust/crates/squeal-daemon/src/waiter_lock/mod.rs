//! One native waiter per clone and consumer, including before registration.
//! No database access. A file left behind on process death is liveness evidence.
mod cleanup;
mod going;
mod hung;
mod notice;
pub use going::{keep_going, now_ms, stopped, stopped_late, went_on, went_on_after_late_end};
pub(crate) use hung::unheard;
pub use hung::{Told, answers_again, tell_differs, tell_full, tell_hung, tell_other, untell};
pub use notice::{Contender, attempt};

pub use cleanup::{Offline, departed};

use crate::{consumers::Key, scratch::Scratch};
use rustix::process::geteuid;
use squeal_keys::digest::sha256_hex;
use std::{
    fs::{self, File, Metadata, OpenOptions, TryLockError},
    io,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Absent,
    Held,
    Free,
}

/// Keep through the entire invocation. Drop leaves the file for waiterless expiry.
#[must_use]
pub struct WaiterLock {
    slot: Slot,
    file: File,
}

impl WaiterLock {
    /// Remove only on proven departure, never for a timeout or ambiguous reply.
    pub fn release(self, remove: bool) -> io::Result<()> {
        if remove {
            let path = self.slot.path()?;
            if !current(&self.file, &path)? {
                return Err(io::Error::other("waiter lock replaced"));
            }
            self.take_notice(None)?;
            self.slot.forget_marks()?;
            if !current(&self.file, &path)? {
                return Err(io::Error::other("waiter lock replaced"));
            }
            // Last operation under exclusion. Openers must verify the inode
            // *after* taking the lock before they can become waiters.
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

/// None means another process holds the lock. Never mistake an error for absence.
pub fn acquire(scratch: &Scratch, key: &Key) -> io::Result<Option<WaiterLock>> {
    Ok(attempt(scratch, key)?.break_value())
}

/// Only Free is evidence for Cleanup.free_lock. Never creates a waiter file.
pub fn state(scratch: &Scratch, key: &Key) -> io::Result<State> {
    state_at(scratch, scratch.socket()?, key)
}

/// `state` for many keys: the caller's look has proven the clone and its `socket`.
pub(crate) fn state_at(scratch: &Scratch, socket: PathBuf, key: &Key) -> io::Result<State> {
    let mut slot = Slot::new(scratch, key);
    slot.socket = Some(socket);
    Ok(match slot.probe(false)? {
        Probe::Absent => State::Absent,
        Probe::Held(_) => State::Held,
        Probe::Locked(_) => State::Free,
    })
}

/// On explicit end or expiry only. Do not rely on an earlier state probe.
pub fn remove(scratch: &Scratch, key: &Key) -> io::Result<()> {
    let slot = Slot::new(scratch, key);
    // A session can renew its mark without ever having had a waiter.
    slot.forget_marks()?;
    if let Probe::Locked(lock) = slot.probe(false)? {
        lock.release(true)?;
    }
    Ok(())
}

enum Probe {
    Absent,
    Held(Contender),
    Locked(WaiterLock),
}

struct Slot {
    scratch: Scratch,
    name: String,
    /// Proven by the caller's look. Without it each path is proven anew.
    socket: Option<PathBuf>,
}

impl Slot {
    fn new(scratch: &Scratch, key: &Key) -> Self {
        let c = key.identity();
        // Key rejects NUL. No path components or generation from the caller.
        let digest = sha256_hex(&[
            scratch.clone_id().as_bytes(),
            b"\0",
            c.worktree_id.as_bytes(),
            b"\0",
            c.session_id.as_bytes(),
            b"\0",
            c.agent_id.as_bytes(),
        ]);
        Self {
            scratch: scratch.clone(),
            name: format!("waiter-{digest}.lock"),
            socket: None,
        }
    }

    fn path(&self) -> io::Result<PathBuf> {
        let socket = match &self.socket {
            Some(proven) => proven.clone(),
            None => self.scratch.socket()?,
        };
        Ok(socket.with_file_name(&self.name))
    }

    fn probe(self, create: bool) -> io::Result<Probe> {
        // Cleanup may unlink between open and flock. Retry a detached inode,
        // never wait for the holder or spin on repeated cleanup.
        for _ in 0..4 {
            let path = self.path()?;
            if inspect(&path, 0)?.is_none() && !create {
                return Ok(Probe::Absent);
            }
            let file = match OpenOptions::new()
                .read(true)
                .write(true)
                .create(create)
                .truncate(false)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(&path)
            {
                Err(e) if e.kind() == io::ErrorKind::NotFound && !create => {
                    return Ok(Probe::Absent);
                }
                result => result?,
            };
            match claim(&file, &path)? {
                None => continue,
                Some(false) => return Ok(Probe::Held(Contender { slot: self, file })),
                Some(true) => return Ok(Probe::Locked(WaiterLock { slot: self, file })),
            }
        }
        Err(io::Error::other("waiter lock changed repeatedly"))
    }
}

fn inspect(path: &Path, max_len: u64) -> io::Result<Option<Metadata>> {
    let stat = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    if !stat.is_file()
        || stat.uid() != geteuid().as_raw()
        || stat.mode() & 0o7777 != 0o600
        || stat.nlink() != 1
        || stat.len() > max_len
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unsafe waiter lock",
        ));
    }
    Ok(Some(stat))
}

fn current(file: &File, path: &Path) -> io::Result<bool> {
    names(path, file, 0)
}

fn names(path: &Path, file: &File, max_len: u64) -> io::Result<bool> {
    let actual = file.metadata()?;
    Ok(inspect(path, max_len)?
        .is_some_and(|named| named.dev() == actual.dev() && named.ino() == actual.ino()))
}

fn claim(file: &File, path: &Path) -> io::Result<Option<bool>> {
    let won = try_lock(file)?;
    Ok(current(file, path)?.then_some(won))
}

fn try_lock(file: &File) -> io::Result<bool> {
    Ok(match file.try_lock() {
        Ok(()) => true,
        Err(TryLockError::WouldBlock) => false,
        Err(TryLockError::Error(e)) => return Err(e),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_open_before_cleanup_cannot_win_on_an_unlinked_inode() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("waiter");
        let create = || {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&path)
                .unwrap()
        };
        let delayed = create();
        let cleanup = File::open(&path).unwrap();
        assert_eq!(claim(&cleanup, &path).unwrap(), Some(true));
        fs::remove_file(&path).unwrap();
        drop(cleanup);
        let successor = create();
        assert_eq!(claim(&successor, &path).unwrap(), Some(true));
        // flock alone would succeed on delayed, giving two winners.
        assert_eq!(claim(&delayed, &path).unwrap(), None);
        assert_eq!(
            claim(&File::open(&path).unwrap(), &path).unwrap(),
            Some(false)
        );
    }
}
