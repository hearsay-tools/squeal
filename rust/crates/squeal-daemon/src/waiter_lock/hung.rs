//! What hooks keep about a daemon that gives no greeting (032-902). Nothing is
//! written while it greets. `.hung` holds the daemon a consumer was told of.
//! `.unheard`, one per clone, holds since when it was seen without any work.
use super::{Key, Scratch, Slot, going::HUNG, going::write};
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
