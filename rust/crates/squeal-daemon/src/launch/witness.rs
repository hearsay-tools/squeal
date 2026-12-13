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
