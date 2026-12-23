//! `repositoryRootOf(root, commonDir)` with bounded reads, each through one nonblocking
//! descriptor. The `.git` file is a regular file of at most 1 MiB, as Git takes ("too large to be
//! a .git file" past 1 MiB, Git 2.43); a FIFO, another special file or a larger one is unread.
//! The common dir's `config` may be any size Node reads: [`git_config`] streams it in bounded
//! memory (row 032-402). The text rules are `squeal_store::layout`'s.

#[path = "git_config.rs"]
mod git_config;

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use rustix::fs::{Mode, OFlags, open};
use squeal_store::layout::{git_dir_named, normalize};

const LIMIT: u64 = 1 << 20;

/// The repository root `capacity.projects` names: `root` when its git dir is the common dir,
/// else the common dir's `core.worktree` or parent when that has the common dir as its git dir
/// (real path), else the common dir.
pub fn repository_root(root: &Path, common_dir: &Path) -> PathBuf {
    if git_dir_is(root, common_dir) {
        return root.to_owned();
    }
    for candidate in git_config::core_worktree(common_dir)
        .into_iter()
        .chain(common_dir.parent().map(Path::to_owned))
    {
        if git_dir_is(&candidate, common_dir) {
            return fs::canonicalize(&candidate).unwrap_or_else(|_| normalize(&candidate));
        }
    }
    common_dir.to_owned()
}

/// `gitDirIs`: the worktree's git dir and the common dir are one real path.
fn git_dir_is(worktree: &Path, common_dir: &Path) -> bool {
    let Some(git_dir) = git_dir_of(worktree) else {
        return false;
    };
    match (fs::canonicalize(git_dir), fs::canonicalize(common_dir)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// `gitDirOf`: `<root>/.git` when it is a directory, else the git dir its regular `.git` file
/// names. `None` where TypeScript returns `null` or throws.
fn git_dir_of(root: &Path) -> Option<PathBuf> {
    let dot_git = root.join(".git");
    let kind = fs::symlink_metadata(&dot_git).ok()?.file_type();
    if kind.is_dir() {
        return Some(dot_git);
    }
    if !kind.is_file() {
        return None;
    }
    git_dir_named(root, &read(&dot_git)?)
}

/// A regular file's text (UTF-8, U+FFFD for bad bytes) through one nonblocking descriptor that
/// does not follow a link.
fn read(path: &Path) -> Option<String> {
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let file = File::from(open(path, flags, Mode::empty()).ok()?);
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= LIMIT).then(|| String::from_utf8_lossy(&bytes).into_owned())
}
