//! Proof that a main session kept working (032-510). Each hook of a new turn
//! or tool call renews `.going` at its start, and each hook that is about to
//! print "keep going" renews it first. Local on purpose: the daemon may never
//! see a hook that ran out of time, and may restart. `.late` names the Stop
//! whose end a waiter recorded. Both hold a time since boot, which no clock
//! change or file time moves and which a waiter that starts late can still
//! compare with its own process start.
use super::*;
use rustix::time::{ClockId, clock_gettime};
use std::os::unix::fs::FileExt;

const GOING: &str = "going";
const LATE: &str = "late";
const LEN: u64 = 16;
/// See `hung.rs`.
pub(super) const HUNG: &str = "hung";
pub(super) const FULL: &str = "full";
pub(super) const OTHER: &str = "other";
pub(super) const DIFFERS: &str = "differs";

/// Milliseconds since boot, suspend included. The clock of a process start.
pub fn now_ms() -> i64 {
    #[cfg(target_os = "linux")]
    let clock = ClockId::Boottime;
    #[cfg(not(target_os = "linux"))]
    let clock = ClockId::Monotonic;
    let now = clock_gettime(clock);
    now.tv_sec * 1000 + now.tv_nsec / 1_000_000
}

impl Slot {
    pub(super) fn mark(&self, name: &str) -> io::Result<PathBuf> {
        Ok(self.path()?.with_extension(name))
    }

    pub(super) fn forget_marks(&self) -> io::Result<()> {
        for name in [GOING, LATE, HUNG, OTHER, FULL, DIFFERS] {
            match fs::remove_file(self.mark(name)?) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => (),
            }
        }
        Ok(())
    }

    pub(super) fn open(&self, name: &str) -> io::Result<File> {
        let path = self.mark(name)?;
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)?;
        if !names(&path, &file, LEN)? {
            return Err(io::Error::other("waiter mark replaced"));
        }
        Ok(file)
    }

    /// Never back to an older Stop, whose recorder may be slow. A value from
    /// the future is from before a reboot.
    fn late(&self, stop: i64, turn: Option<u64>) -> io::Result<()> {
        let file = self.open(LATE)?;
        file.lock()?;
        match (self.read(LATE).ok().flatten(), turn) {
            (Some((at, _)), _) if at > stop && at <= now_ms() => Ok(()),
            (_, Some(turn)) | (Some((_, turn)), None) => write(&file, stop, turn),
            (None, None) => Ok(()),
        }
    }

    pub(super) fn read(&self, name: &str) -> io::Result<Option<(i64, u64)>> {
        let path = self.mark(name)?;
        if inspect(&path, LEN)?.is_none() {
            return Ok(None);
        }
        // Created but not yet written: a hook is starting. Not "no mark".
        let bytes = fs::read(&path)?.try_into();
        let value = u128::from_be_bytes(bytes.map_err(|_| io::ErrorKind::InvalidData)?);
        Ok(Some(((value >> 64) as i64, value as u64)))
    }
}

/// One small write in place. A reader sees the old or the new value.
pub(super) fn write(file: &File, at: i64, turn: u64) -> io::Result<()> {
    let value = (u128::from(at as u64) << 64) | u128::from(turn);
    file.write_all_at(&value.to_be_bytes(), 0)
}

pub fn keep_going(scratch: &Scratch, key: &Key) -> io::Result<()> {
    write(&Slot::new(scratch, key).open(GOING)?, now_ms(), 0)
}

/// An error is not a proof either way. Never read it as "stopped".
pub fn went_on(scratch: &Scratch, key: &Key, stop: i64) -> io::Result<bool> {
    let mark = Slot::new(scratch, key).read(GOING)?;
    Ok(mark.is_some_and(|(at, _)| at >= stop))
}

/// Before the end of `turn` is asked for on behalf of the Stop at `stop`.
pub fn stopped_late(scratch: &Scratch, key: &Key, stop: i64, turn: u64) -> io::Result<()> {
    Slot::new(scratch, key).late(stop, Some(turn))
}

/// Every Stop's waiter first: the session stopped again after a late end.
pub fn stopped(scratch: &Scratch, key: &Key, stop: i64) -> io::Result<()> {
    let slot = Slot::new(scratch, key);
    match slot.read(LATE)? {
        Some(_) => slot.late(stop, None),
        None => Ok(()),
    }
}

/// The end of this very turn was recorded late, and a hook ran since.
pub fn went_on_after_late_end(scratch: &Scratch, key: &Key, turn: u64) -> bool {
    match Slot::new(scratch, key).read(LATE) {
        Ok(Some((stop, of))) if of == turn => !matches!(went_on(scratch, key, stop), Ok(false)),
        _ => false,
    }
}
