use super::registry::ROOTS;
use crate::{
    registration::{LIMIT, clean_abandoned},
    scratch::Scratch,
};
use rustix::process::geteuid;
use std::{
    fs, io,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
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
    let healed = private_again(&parent)?;
    let healed = healed.then(|| format!("made the folder {} private again", parent.display()));
    let left = clear(&parent);
    if let Ok(id) = squeal_store::layout::worktree_id_for(anchor) {
        for text in healed.iter().chain(&left) {
            scratch.log(&id, text);
        }
    }
    Ok(parent)
}

/// A runner that outlived its daemon can make this folder again with the mode
/// of its umask, after another daemon removed it (032-711). Then it becomes
/// private through its own descriptor. The folder above it was checked as ours
/// and private, so nobody else can have put anything in. A link, another user,
/// another place or a mode that stays wrong is refused. True: it was healed.
fn private_again(parent: &Path) -> io::Result<bool> {
    let refused = || io::Error::other(format!("not our private folder: {}", parent.display()));
    let dir = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
        .open(parent)
        .map_err(|_| refused())?;
    let ours = || -> io::Result<u32> {
        let (held, named) = (dir.metadata()?, parent.symlink_metadata()?);
        if (held.dev(), held.ino()) != (named.dev(), named.ino())
            || !named.is_dir()
            || named.uid() != geteuid().as_raw()
            || parent.canonicalize()?.as_os_str() != parent.as_os_str()
        {
            return Err(refused());
        }
        Ok(named.mode() & 0o7777)
    };
    if ours()? == 0o700 {
        return Ok(false);
    }
    dir.set_permissions(fs::Permissions::from_mode(0o700))?;
    if ours()? != 0o700 {
        return Err(refused());
    }
    Ok(true)
}

/// Clears what earlier daemons left. A runner that outlived its daemon can
/// still write there, so nothing in the folder ends a start (032-711). What
/// stays is for the next one. The answer is one line for the log.
fn clear(parent: &Path) -> Option<String> {
    let (mut total, mut stay, mut first) = (ROOTS * LIMIT, 0, None);
    let mut keep = |what: &dyn std::fmt::Display, e: io::Error| {
        stay += 1;
        first.get_or_insert_with(|| format!("{what}: {e}"));
    };
    match fs::read_dir(parent) {
        Err(e) => keep(&"the folder", e),
        Ok(entries) => {
            for entry in entries {
                if total == 0 {
                    keep(&"the rest", io::Error::other("cleanup limit of one start"));
                    break;
                }
                let name = match entry {
                    Ok(entry) => entry.file_name(),
                    Err(e) => {
                        keep(&"the rest", e);
                        break;
                    }
                };
                // The folder itself counts too.
                let share = LIMIT.min(total);
                let mut left = share;
                if let Err(e) = clean_abandoned(parent, &name, &mut left) {
                    keep(&name.display(), e);
                }
                total = total.saturating_sub(share - left + 1);
            }
        }
    }
    let text = format!(
        "could not clear {stay} of the entries that earlier daemons left in {}: {}",
        parent.display(),
        first?
    );
    Some(text)
}

/// At the end of the daemon. What a start could not clear keeps the folder.
pub(super) fn remove(parent: &Path) -> io::Result<()> {
    match fs::remove_dir(parent) {
        Err(e) if e.kind() == io::ErrorKind::DirectoryNotEmpty => Ok(()),
        ended => ended,
    }
}
