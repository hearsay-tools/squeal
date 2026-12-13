use crate::{registration::cleanup_abandoned, scratch::Scratch};
use std::{
    fs, io,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
};

pub(super) fn separate(root: &Path, parent: &Path) -> bool {
    !parent.starts_with(root) && !root.starts_with(parent)
}

/// Private sibling of the socket, not of any worktree or SQLite file.
/// Called once under lifetime ownership, before an Owners pool exists.
pub(super) fn prepare(scratch: &Scratch, anchor: &Path) -> io::Result<PathBuf> {
    let socket = scratch.socket()?;
    let private = socket.parent().ok_or(io::ErrorKind::InvalidData)?;
    let lock = scratch.launch_lock()?;
    let main = lock.ancestors().nth(3).ok_or(io::ErrorKind::InvalidData)?;
    if !separate(main, private) || !separate(anchor, private) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let parent = private.join(format!("owners-{}", scratch.clone_id()));
    if let Err(e) = fs::DirBuilder::new().mode(0o700).create(&parent)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(e);
    }
    let m = parent.symlink_metadata()?;
    if !m.is_dir()
        || m.uid() != rustix::process::geteuid().as_raw()
        || m.mode() & 0o7777 != 0o700
        || parent.canonicalize()?.as_os_str() != parent.as_os_str()
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    for (i, entry) in fs::read_dir(&parent)?.enumerate() {
        if i >= super::registry::ROOTS {
            return Err(io::ErrorKind::InvalidData.into());
        }
        cleanup_abandoned(&parent, &entry?.file_name())?;
    }
    Ok(parent)
}
