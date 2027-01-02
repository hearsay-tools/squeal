//! What hooks keep about a daemon that gives no greeting (032-902). Nothing is
//! written while it greets. `.hung` holds the daemon a consumer was told of.
//! `.unheard`, one per clone, holds since when it was seen without any work.
use super::{
    Key, Scratch, Slot,
    going::{DIFFERS, FULL, HUNG, OTHER, write},
};
use std::{fs, io};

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

/// What a consumer hears once, each with a mark of its own.
#[derive(Clone, Copy)]
pub enum Told {
    Hung,
    Other,
    Full,
    Differs,
}

/// The call that took this on could not print it, so a later one says it.
pub fn untell(scratch: &Scratch, key: &Key, what: Told) -> io::Result<()> {
    let name = match what {
        Told::Hung => HUNG,
        Told::Other => OTHER,
        Told::Full => FULL,
        Told::Differs => DIFFERS,
    };
    fs::remove_file(Slot::new(scratch, key).mark(name)?)
}

/// Whether this call is the one that tells its consumer that `daemon`, by its
/// pid and start, hangs. Calls that run at once say it once.
pub fn tell_hung(scratch: &Scratch, key: &Key, daemon: (u32, i64)) -> io::Result<bool> {
    let slot = Slot::new(scratch, key);
    let file = slot.open(HUNG)?;
    file.lock()?;
    let (pid, start) = daemon;
    if matches!(slot.read(HUNG), Ok(Some(told)) if told == (start, pid.into())) {
        return Ok(false);
    }
    write(&file, start, pid.into())?;
    Ok(true)
}

/// Whether this consumer was told of a daemon that hangs, and owes the news
/// that one answers. True once.
pub fn answers_again(scratch: &Scratch, key: &Key) -> io::Result<bool> {
    match fs::remove_file(Slot::new(scratch, key).mark(HUNG)?) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        removed => removed.map(|()| true),
    }
}

/// A clone served by another version: only the first call per consumer and
/// daemon incarnation should tell the agent how to stop it.
pub fn tell_other(scratch: &Scratch, key: &Key, incarnation: &str) -> io::Result<bool> {
    let id = u128::from_str_radix(incarnation, 16).map_err(|_| io::ErrorKind::InvalidData)?;
    tell(scratch, key, OTHER, ((id >> 64) as i64, id as u64))
}

/// The capacity notice belongs to the session, not a daemon incarnation.
pub fn tell_full(scratch: &Scratch, key: &Key) -> io::Result<bool> {
    tell(scratch, key, FULL, (0, 0))
}

/// A session whose environment keeps it out hears it once (032-1232).
pub fn tell_differs(scratch: &Scratch, key: &Key) -> io::Result<bool> {
    tell(scratch, key, DIFFERS, (0, 0))
}

fn tell(scratch: &Scratch, key: &Key, name: &str, mark: (i64, u64)) -> io::Result<bool> {
    let slot = Slot::new(scratch, key);
    let file = slot.open(name)?;
    match file.try_lock() {
        Ok(()) => (),
        Err(fs::TryLockError::WouldBlock) => return Ok(false),
        Err(fs::TryLockError::Error(e)) => return Err(e),
    }
    if slot.read(name).ok().flatten() == Some(mark) {
        return Ok(false);
    }
    write(&file, mark.0, mark.1)?;
    Ok(true)
}
