//! What hooks keep about a daemon that gives no greeting (032-902). Nothing is
//! written while it greets. `.hung` holds the daemon a consumer was told of.
//! `.unheard`, one per clone, holds since when it was seen without any work.
use super::{
    Key, Scratch, Slot,
    going::{DIFFERS, FULL, HUNG, OTHER, write},
};
use std::{
    fs::{self, File},
    io,
};

const UNHEARD: &str = "unheard";

/// Since when each look found the daemon exactly as `seen`, up to `now`.
pub(crate) fn unheard(scratch: &Scratch, seen: u64, now: i64) -> io::Result<i64> {
    let slot = Slot {
        scratch: scratch.clone(),
        name: format!("daemon-{}.lock", scratch.clone_id()),
        socket: None,
    };
    if let Ok(Some((since, was))) = slot.read(UNHEARD)
        && was == seen
        && since <= now
    {
        return Ok(since);
    }
    write(&slot.open(UNHEARD)?, now, seen)?;
    Ok(now)
}

/// The mark of this call for what its consumer hears once.
pub struct Told {
    slot: Slot,
    name: &'static str,
    file: File,
    mark: (i64, u64),
}

impl Told {
    fn new(slot: Slot, name: &'static str, file: File, mark: (i64, u64)) -> io::Result<Self> {
        write(&file, mark.0, mark.1)?;
        file.unlock()?;
        Ok(Self {
            slot,
            name,
            file,
            mark,
        })
    }

    /// This call could not print it, so a later one says it. Not if another
    /// call has told something newer since. Emptied, not removed: one that
    /// waits for the lock has the file open already.
    pub fn take_back(self) -> io::Result<()> {
        self.file.lock()?;
        if self.slot.read(self.name)? == Some(self.mark) {
            self.file.set_len(0)?;
        }
        Ok(())
    }
}

/// The mark if this call is the one that tells its consumer that `daemon`, by
/// its pid and start, hangs. Calls that run at once say it once.
pub fn tell_hung(
    scratch: &Scratch,
    key: &Key,
    (pid, start): (u32, i64),
) -> io::Result<Option<Told>> {
    let slot = Slot::new(scratch, key);
    let file = slot.open(HUNG)?;
    file.lock()?;
    let mark = (start, pid.into());
    if matches!(slot.read(HUNG), Ok(Some(told)) if told == mark) {
        return Ok(None);
    }
    Told::new(slot, HUNG, file, mark).map(Some)
}

/// Whether this consumer was told of a daemon that hangs, and owes the news
/// that one answers. True once.
pub fn answers_again(scratch: &Scratch, key: &Key) -> io::Result<bool> {
    let slot = Slot::new(scratch, key);
    // An empty one was taken back.
    if !matches!(slot.read(HUNG), Ok(Some(_))) {
        return Ok(false);
    }
    match fs::remove_file(slot.mark(HUNG)?) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        removed => removed.map(|()| true),
    }
}

/// A clone served by another version: only the first call per consumer and
/// daemon incarnation should tell the agent how to stop it.
pub fn tell_other(scratch: &Scratch, key: &Key, incarnation: &str) -> io::Result<Option<Told>> {
    let id = u128::from_str_radix(incarnation, 16).map_err(|_| io::ErrorKind::InvalidData)?;
    tell(scratch, key, OTHER, ((id >> 64) as i64, id as u64))
}

/// The capacity notice belongs to the session, not a daemon incarnation.
pub fn tell_full(scratch: &Scratch, key: &Key) -> io::Result<Option<Told>> {
    tell(scratch, key, FULL, (0, 0))
}

/// A session whose environment keeps it out hears it once (032-1232).
pub fn tell_differs(scratch: &Scratch, key: &Key) -> io::Result<Option<Told>> {
    tell(scratch, key, DIFFERS, (0, 0))
}

fn tell(
    scratch: &Scratch,
    key: &Key,
    name: &'static str,
    mark: (i64, u64),
) -> io::Result<Option<Told>> {
    let slot = Slot::new(scratch, key);
    let file = slot.open(name)?;
    match file.try_lock() {
        Ok(()) => (),
        Err(fs::TryLockError::WouldBlock) => return Ok(None),
        Err(fs::TryLockError::Error(e)) => return Err(e),
    }
    if slot.read(name).ok().flatten() == Some(mark) {
        return Ok(None);
    }
    Told::new(slot, name, file, mark).map(Some)
}
