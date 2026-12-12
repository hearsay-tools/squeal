//! The initial `tree` request. Disk controls the mode, even with git's
//! core.filemode or core.symlinks disabled. Only the blob can come from git.

use super::Tree;
use squeal_json::{Object, Value};
use squeal_keys::files::{ObjectFormat, blob_hash};
use std::fs::{self, Metadata};
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TreeEntry {
    pub path: String,
    /// Git SHA-1 of the bytes on disk, even in a SHA-256 worktree.
    pub blob: String,
    pub mode: TreeMode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TreeMode {
    Plain,
    Executable,
    Link,
}

impl From<TreeEntry> for Value {
    fn from(entry: TreeEntry) -> Self {
        let mut obj = Object::new();
        obj.insert("path", entry.path);
        obj.insert("blob", entry.blob);
        match entry.mode {
            TreeMode::Plain => (),
            TreeMode::Executable => obj.insert("mode", "x"),
            TreeMode::Link => obj.insert("mode", "link"),
        }
        obj.into()
    }
}

impl Tree<'_> {
    /// The first argument to `tree`. A missing or unreadable file after
    /// listing is no longer an entry. Git listing errors are not empty trees.
    pub fn tree_entries(&self) -> io::Result<Vec<TreeEntry>> {
        let paths = self.tree_paths()?;
        let mut clean = self.clean_index(&paths)?;
        let mut entries = Vec::with_capacity(paths.len());
        for path in paths {
            let at = self.root.join(&path);
            let Some(stat) = stat_file(&at) else { continue };
            let (blob, mode) = if let Some(candidate) = clean.remove(path.as_str())
                && candidate.matches(&stat)
            {
                (candidate.oid, mode(&stat))
            } else if let Ok((bytes, mode)) = read_file(&at, &stat) {
                (blob_hash(&bytes, ObjectFormat::Sha1), mode)
            } else {
                continue;
            };
            entries.push(TreeEntry { path, blob, mode });
        }
        Ok(entries)
    }
}

pub(super) fn stat_file(at: &Path) -> Option<Metadata> {
    fs::symlink_metadata(at)
        .ok()
        .filter(|s| s.is_file() || s.is_symlink())
}

fn mode(stat: &Metadata) -> TreeMode {
    if stat.is_symlink() {
        TreeMode::Link
    } else if stat.mode() & 0o111 != 0 {
        TreeMode::Executable
    } else {
        TreeMode::Plain
    }
}

fn read_file(at: &Path, stat: &Metadata) -> io::Result<(Vec<u8>, TreeMode)> {
    if stat.is_symlink() {
        // Node's readlink returns UTF-8 text, not the contents of the target.
        let target = fs::read_link(at)?;
        return Ok((target.to_string_lossy().as_bytes().to_vec(), TreeMode::Link));
    }
    // Do not follow a link or block on a FIFO swapped in since lstat.
    let mut file = fs::File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(at)?;
    let current = file.metadata()?;
    if !current.is_file() {
        return Err(io::Error::other("not a file"));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok((bytes, mode(&current)))
}
