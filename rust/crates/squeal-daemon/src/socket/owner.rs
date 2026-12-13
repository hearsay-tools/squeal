use super::{Scratch, sys};
use std::fs::{self, File, Metadata, Permissions};
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::UnixListener;
use std::path::Path;

pub(super) struct Owner<'a> {
    scratch: &'a Scratch,
    lock: &'a File,
    socket: Metadata,
}

fn verify(path: &Path, expected: &Metadata) -> io::Result<()> {
    let actual = fs::symlink_metadata(path)?;
    if (actual.dev(), actual.ino()) != (expected.dev(), expected.ino()) {
        return Err(io::Error::other("clone lock or socket replaced"));
    }
    Ok(())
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
        let path = scratch.socket()?;
        let listener = UnixListener::bind(&path)?;
        fs::set_permissions(&path, Permissions::from_mode(0o600))?;
        let socket = fs::symlink_metadata(scratch.socket()?)?;
        Ok((
            Self {
                scratch,
                lock,
                socket,
            },
            listener,
        ))
    }

    pub fn remove(&self) -> io::Result<()> {
        check(self.scratch, self.lock)?;
        let path = self.scratch.socket()?;
        verify(&path, &self.socket)?;
        fs::remove_file(path)
    }
}
