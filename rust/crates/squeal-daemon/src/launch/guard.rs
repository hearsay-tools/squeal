use crate::scratch::Scratch;
use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

pub(super) fn exclusive(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    file.try_lock()?;
    Ok(file)
}

pub(super) fn lifetime(scratch: &Scratch) -> io::Result<File> {
    let file = exclusive(&scratch.lifetime_lock()?)?;
    super::witness::invalidate(scratch)?;
    Ok(file)
}

/// The sole authority to bind and serve. Drop only after socket and writers close.
#[derive(Debug)]
pub struct ServerGuard {
    pub(super) file: File,
    pub(super) incarnation: String,
}

impl ServerGuard {
    /// For an explicitly foreground server. Never wait behind a running owner.
    pub fn acquire(scratch: &Scratch) -> io::Result<Self> {
        let file = lifetime(scratch)?;
        Self::new(file)
    }

    /// Dedicated child entry only, before reading stdin or starting threads or
    /// children. Adopt the *same* locked open file description, not another open.
    pub fn inherit(scratch: &Scratch) -> io::Result<Self> {
        let file = File::from(io::stdin().as_fd().try_clone_to_owned()?);
        clear_stdin()?;
        let actual = file.metadata()?;
        let expected = scratch.lifetime_lock()?.symlink_metadata()?;
        if actual.dev() != expected.dev() || actual.ino() != expected.ino() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "wrong daemon lifetime descriptor",
            ));
        }
        file.try_lock()?;
        super::witness::invalidate(scratch)?;
        Self::new(file)
    }

    fn new(file: File) -> io::Result<Self> {
        let mut bytes = [0; 16];
        File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        let incarnation = format!("{:032x}", u128::from_ne_bytes(bytes));
        Ok(Self { file, incarnation })
    }

    pub fn lifetime_file(&self) -> &File {
        &self.file
    }

    pub fn incarnation(&self) -> &str {
        &self.incarnation
    }
}

#[allow(unsafe_code)]
fn clear_stdin() -> io::Result<()> {
    let null = File::open("/dev/null")?;
    // SAFETY: stdin remains valid throughout the atomic replacement. The
    // private handoff fd is already duplicated with CLOEXEC above.
    if unsafe { libc::dup2(null.as_raw_fd(), libc::STDIN_FILENO) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
