//! What hides a file from git's listing of the worktree (032-767).
use super::{DiskInstall, optional};
use rustix::fs::{AtFlags, FileType, statat};
use std::{fmt, io};

/// The listing never looks past one of these (`listing/inspect.rs`).
pub(crate) enum Boundary {
    Repository(String),
    Link(String),
}
impl fmt::Display for Boundary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Repository(dir) => write!(f, "of the nested repository {dir}"),
            Self::Link(dir) => write!(f, "behind the linked folder {dir}"),
        }
    }
}

impl DiskInstall {
    /// The first one above this path. None says that git answers for it, so
    /// the next listing tells what is there.
    pub(crate) fn boundary(&self, path: &str) -> io::Result<Option<Boundary>> {
        for (end, _) in path.match_indices('/') {
            let dir = &path[..end];
            let found = self.root.at(dir, false, |parent, name, stat| {
                if FileType::from_raw_mode(stat.st_mode) == FileType::Symlink {
                    return Ok(Some(Boundary::Link(dir.into())));
                }
                let git = std::path::Path::new(name).join(".git");
                Ok(match statat(parent, &git, AtFlags::SYMLINK_NOFOLLOW) {
                    Ok(_) => Some(Boundary::Repository(dir.into())),
                    Err(rustix::io::Errno::NOENT | rustix::io::Errno::NOTDIR) => None,
                    Err(e) => return Err(e.into()),
                })
            });
            if let Some(found) = self.observe("boundary", dir, optional(found))?.flatten() {
                return Ok(Some(found));
            }
        }
        Ok(None)
    }
}
