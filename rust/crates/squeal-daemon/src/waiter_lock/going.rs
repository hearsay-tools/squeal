//! Proof that a main session kept working (032-510). Each hook of a new turn
//! or tool call renews it at its start, and each hook that is about to print
//! "keep going" renews it first. Local on purpose: the daemon may never see a
//! hook that ran out of time, and may restart. Only the time counts.
use super::*;
use std::time::SystemTime;

impl Slot {
    fn going(&self) -> io::Result<PathBuf> {
        Ok(self.path()?.with_extension("going"))
    }

    pub(super) fn forget_going(&self) -> io::Result<()> {
        match fs::remove_file(self.going()?) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

pub fn keep_going(scratch: &Scratch, key: &Key) -> io::Result<()> {
    let path = Slot::new(scratch, key).going()?;
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)?;
    if !current(&file, &path)? {
        return Err(io::Error::other("going mark replaced"));
    }
    file.set_modified(SystemTime::now())
}

/// An error is not a proof either way. Never read it as "stopped".
pub fn went_on(scratch: &Scratch, key: &Key, since: SystemTime) -> io::Result<bool> {
    Ok(match inspect(&Slot::new(scratch, key).going()?, 0)? {
        Some(mark) => mark.modified()? > since,
        None => false,
    })
}
