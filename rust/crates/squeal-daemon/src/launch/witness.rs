//! One unlinkable capability per clone. Every access is under lifetime.
use crate::scratch::Scratch;
use rustix::process::geteuid;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

fn signature(scratch: &Scratch) -> String {
    format!("squeal-dev:suspended:1:{}\n", scratch.clone_id())
}

fn same(left: &Metadata, right: &Metadata) -> bool {
    left.dev() == right.dev() && left.ino() == right.ino()
}

fn check(ok: bool) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

/// Refuse foreign files. Do not follow a link, block on a FIFO, remove a
/// replacement or open a hard link to a database. As for scratch itself,
/// the private directory is trusted against concurrent same-uid tampering.
fn remove(scratch: &Scratch, expected: Option<&File>) -> io::Result<()> {
    let path = scratch.socket()?.with_extension("suspended");
    let stat = match path.symlink_metadata() {
        Ok(stat) => stat,
        Err(e) if expected.is_none() && e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if let Some(file) = expected {
        check(same(&stat, &file.metadata()?))?;
    }
    let magic = signature(scratch);
    check(
        stat.is_file()
            && stat.nlink() == 1
            && stat.uid() == geteuid().as_raw()
            && stat.mode() & 0o7777 == 0o600
            && stat.len() == magic.len() as u64,
    )?;
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)?;
    check(same(&stat, &file.metadata()?))?;
    let mut bytes = vec![0; magic.len()];
    file.read_exact(&mut bytes)?;
    check(bytes == magic.as_bytes() && same(&stat, &path.symlink_metadata()?))?;
    fs::remove_file(path)
}

pub(super) fn invalidate(scratch: &Scratch) -> io::Result<()> {
    remove(scratch, None)
}

#[cfg(feature = "daemon-allocator")]
pub(crate) use suspension::Witness;

#[cfg(feature = "daemon-allocator")]
mod suspension {
    use super::*;
    use crate::launch::guard::{ServerGuard, exclusive};
    use std::io::Write;

    /// The open descriptor prevents inode reuse. The file contents only
    /// distinguish our namespace from foreign files. They confer no authority.
    pub(crate) struct Witness {
        scratch: Scratch,
        file: Option<File>,
        incarnation: String,
    }

    impl ServerGuard {
        pub(crate) fn suspend(self, scratch: &Scratch) -> io::Result<Witness> {
            check(same(
                &self.file.metadata()?,
                &scratch.lifetime_lock()?.symlink_metadata()?,
            ))?;
            let path = scratch.socket()?.with_extension("suspended");
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(&path)?;
            let stat = file.metadata()?;
            let written = check(stat.mode() & 0o7777 == 0o600 && stat.nlink() == 1)
                .and_then(|_| file.write_all(signature(scratch).as_bytes()));
            if let Err(error) = written {
                // Only this creator may remove an incomplete witness.
                let current = path.symlink_metadata()?;
                if current.nlink() == 1 && same(&stat, &current) {
                    fs::remove_file(path)?;
                }
                return Err(error);
            }
            Ok(Witness {
                scratch: scratch.clone(),
                file: Some(file),
                incarnation: self.incarnation,
            })
        }
    }

    impl Witness {
        // Cleanup is also nonblocking. Never spend an old capability on a
        // successor's sentinel, even when both were created in the same ms.
        fn take(&mut self) -> io::Result<File> {
            let retained = self.file.take().expect("single witness consumption");
            let lifetime = exclusive(&self.scratch.lifetime_lock()?)?;
            remove(&self.scratch, Some(&retained))?;
            Ok(lifetime)
        }

        pub(crate) fn resume(mut self) -> io::Result<ServerGuard> {
            Ok(ServerGuard {
                file: self.take()?,
                incarnation: std::mem::take(&mut self.incarnation),
            })
        }
    }

    impl Drop for Witness {
        fn drop(&mut self) {
            if self.file.is_some() {
                // Lost output. A competing holder invalidates it instead. On
                // unsafe layout leave cleanup to a later verified owner.
                let _ = self.take();
            }
        }
    }
}
