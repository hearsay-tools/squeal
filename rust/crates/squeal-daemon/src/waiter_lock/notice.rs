//! One-use proof of a displaced waiter. Only an actual entry or departure
//! consumes it, never a liveness probe. The marker itself stays empty.
use super::*;
use squeal_keys::digest::sha256;
use std::{
    io::{Read, Write},
    ops::ControlFlow::{self, Break, Continue},
    time::SystemTime,
};

/// The exact open file on which the initial nonblocking flock lost.
pub struct Contender {
    pub(super) slot: Slot,
    pub(super) file: File,
}

/// A new waiter always invalidates a prior notice before it can admit.
pub fn attempt(scratch: &Scratch, key: &Key) -> io::Result<ControlFlow<WaiterLock, Contender>> {
    match Slot::new(scratch, key).probe(true)? {
        Probe::Locked(lock) => {
            lock.take_notice(None)?;
            Ok(Break(lock))
        }
        Probe::Held(busy) => Ok(Continue(busy)),
        Probe::Absent => Err(io::ErrorKind::NotFound.into()),
    }
}

impl Contender {
    /// Never reopen, recreate, or follow a replaced marker. Only the matching
    /// notice can transfer exclusion. Caller bounds waiting and notice age.
    pub fn try_handoff(
        self,
        pin: &[u8; 32],
    ) -> io::Result<ControlFlow<Option<(WaiterLock, SystemTime)>, Self>> {
        if !try_lock(&self.file)? {
            return Ok(Continue(self));
        }
        if !current(&self.file, &self.slot.path()?)? {
            return Ok(Break(None));
        }
        let lock = WaiterLock {
            slot: self.slot,
            file: self.file,
        };
        if let Some(written) = lock.take_notice(Some(lock.digest(pin)?))? {
            return Ok(Break(Some((lock, written))));
        }
        Ok(Break(None))
    }
}

impl WaiterLock {
    fn digest(&self, pin: &[u8; 32]) -> io::Result<[u8; 32]> {
        let marker = self.file.metadata()?;
        Ok(sha256(&[
            self.slot.name.as_bytes(),
            &marker.dev().to_be_bytes(),
            &marker.ino().to_be_bytes(),
            pin,
        ]))
    }

    /// Called only on confirmed displacement, before releasing the marker.
    pub fn notify(&self, pin: &[u8; 32]) -> io::Result<()> {
        let marker = self.slot.path()?;
        if !current(&self.file, &marker)? {
            return Err(io::Error::other("waiter lock replaced"));
        }
        let path = marker.with_extension("notice");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)?;
        if !current(&file, &path)? {
            return Err(io::Error::other("waiter notice replaced"));
        }
        file.write_all(&self.digest(pin)?)
    }

    pub(super) fn take_notice(&self, expected: Option<[u8; 32]>) -> io::Result<Option<SystemTime>> {
        let path = self.slot.path()?.with_extension("notice");
        let Some(stat) = inspect(&path, 32)? else {
            return Ok(None);
        };
        let mut file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)?;
        let actual = file.metadata()?;
        if actual.dev() != stat.dev() || actual.ino() != stat.ino() {
            return Err(io::Error::other("waiter notice replaced"));
        }
        // A killed publisher may have created only a prefix. It cannot grant.
        let mut digest = [0; 32];
        let complete = stat.len() == 32;
        if complete {
            file.read_exact(&mut digest)?;
            // A same-turn loser cannot steal a later Stop's handoff.
            if expected.is_some_and(|pin| pin != digest) {
                return Ok(None);
            }
        }
        if !inspect(&path, 32)?.is_some_and(|s| {
            s.dev() == actual.dev() && s.ino() == actual.ino() && s.len() == stat.len()
        }) {
            return Err(io::Error::other("waiter notice replaced"));
        }
        fs::remove_file(path)?;
        Ok(complete.then_some(stat.modified()?))
    }
}
