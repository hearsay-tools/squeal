use super::{Scratch, sys};
use crate::scratch::Place;
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::fs::{self, File, Metadata, Permissions};
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

pub(super) struct Owner<'a> {
    scratch: &'a Scratch,
    lock: &'a File,
    socket: Metadata,
    /// Where clients look for it.
    path: PathBuf,
}

fn verify(path: &Path, expected: &Metadata) -> io::Result<()> {
    let actual = fs::symlink_metadata(path)?;
    if (actual.dev(), actual.ino()) != (expected.dev(), expected.ino()) {
        return Err(io::Error::other("clone lock or socket replaced"));
    }
    Ok(())
}

fn missing(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

pub(super) fn check(scratch: &Scratch, lock: &File) -> io::Result<()> {
    verify(&scratch.lifetime_lock()?, &lock.metadata()?)?;
    // Same open file description as the lifetime guard. Never unlock it.
    lock.try_lock().map_err(Into::into)
}

impl<'a> Owner<'a> {
    pub fn bind(scratch: &'a Scratch, lock: &'a File) -> io::Result<(Self, UnixListener)> {
        check(scratch, lock)?;
        let path = scratch.socket()?;
        match fs::symlink_metadata(&path) {
            Ok(old) => {
                match sys::connect(&scratch.socket()?) {
                    Ok(_) => return Err(io::ErrorKind::AddrInUse.into()),
                    Err(e) if e.raw_os_error() == Some(libc::ECONNREFUSED) => {}
                    Err(e) => return Err(e),
                }
                verify(&scratch.socket()?, &old)?;
                fs::remove_file(path)?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        // bind has no mode parameter. Do not change the process umask, even
        // briefly: other threads may be creating private directories.
        let stage = scratch
            .socket()?
            .with_file_name(&crate::primitives::random_hex()?[..24]);
        if stage.as_os_str().len() >= 104 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let listener = UnixListener::bind(&stage)?;
        let socket = fs::symlink_metadata(&stage)?;
        let publish = || -> io::Result<()> {
            fs::set_permissions(&stage, Permissions::from_mode(0o600))?;
            check(scratch, lock)?;
            let path = scratch.socket()?;
            verify(&stage, &socket)?;
            // As with bind, never replace an endpoint won by another caller.
            renameat_with(CWD, &stage, CWD, path, RenameFlags::NOREPLACE)?;
            Ok(())
        };
        if let Err(error) = publish() {
            verify(&stage, &socket)?;
            fs::remove_file(stage)?;
            return Err(error);
        }
        let path = scratch.socket()?;
        verify(&path, &socket)?;
        Ok((
            Self {
                scratch,
                lock,
                socket,
                path,
            },
            listener,
        ))
    }

    /// Whether a client can still find this socket (032-713). Any other error,
    /// as a mode or a mount gives, proves nothing: it can.
    pub fn named(&self) -> bool {
        match fs::symlink_metadata(&self.path) {
            Ok(now) => (now.dev(), now.ino()) == (self.socket.dev(), self.socket.ino()),
            Err(e) => !missing(&e),
        }
    }

    /// Unlink when the clone is gone, else `None`. Also done when the socket is. A new clone at the path has
    /// its own lock, so ours excludes no daemon there. The listener does: `bind`
    /// never replaces a name that answers. Call this while it still listens.
    pub fn leave(&self) -> Option<io::Result<()>> {
        // Deleted before us: nothing to unlink. Another one in its place stays
        // an error of the checks below.
        if fs::symlink_metadata(&self.path).is_err_and(|e| missing(&e)) {
            return Some(Ok(()));
        }
        if self.scratch.place() == Place::Here {
            return None;
        }
        Some(self.unlink())
    }
    fn unlink(&self) -> io::Result<()> {
        let path = self.scratch.socket_path()?;
        verify(&path, &self.socket)?;
        fs::remove_file(path)
    }

    pub fn remove(&self) -> io::Result<()> {
        check(self.scratch, self.lock)?;
        self.scratch.socket()?;
        self.unlink()
    }
}
