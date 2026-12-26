//! What hides a file from the listing of the worktree (032-767).
use super::{DiskInstall, optional};
use rustix::fs::FileType;
use std::{fmt, io};

/// A linked folder. The listing never looks past one (`listing/inspect.rs`).
/// It does look into a nested repository, for what a test reads there.
pub(crate) struct Boundary(String);
impl fmt::Display for Boundary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "behind the linked folder {}", self.0)
    }
}

impl DiskInstall {
    /// The first one above this path. None says that the next listing tells
    /// what is there.
    pub(crate) fn boundary(&self, path: &str) -> io::Result<Option<Boundary>> {
        for (end, _) in path.match_indices('/') {
            let dir = &path[..end];
            let link = self.root.at(dir, false, |_, _, stat| {
                Ok(FileType::from_raw_mode(stat.st_mode) == FileType::Symlink)
            });
            if self.observe("boundary", dir, optional(link))? == Some(true) {
                return Ok(Some(Boundary(dir.into())));
            }
        }
        Ok(None)
    }
}
