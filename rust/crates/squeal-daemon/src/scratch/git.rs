//! Accept conventional git-init/clone roots and git worktree add siblings only.
//! A .git pointer by itself is not evidence that the clone registered this root.

use super::{Namespace, check, owner, text};
use squeal_store::layout;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub(super) fn directory(path: &Path, ns: Namespace) -> io::Result<fs::Metadata> {
    let stat = fs::symlink_metadata(path)?;
    check(
        stat.is_dir()
            && owner(&stat)
            && ns.safe_mode(&stat)
            && path.as_os_str() == fs::canonicalize(path)?.as_os_str(),
        path,
    )?;
    Ok(stat)
}

pub(super) fn line(path: &Path, ns: Namespace) -> io::Result<String> {
    let stat = fs::symlink_metadata(path)?;
    check(ns.safe_mode(&stat), path)?;
    let value = text(path, 8192)?;
    let value = value.strip_suffix('\n').unwrap_or(&value);
    check(
        !value.is_empty() && !value.contains(['\n', '\r', '\0']),
        path,
    )?;
    Ok(value.to_owned())
}

pub(super) fn common(root: &Path, ns: Namespace) -> io::Result<PathBuf> {
    check(root.is_absolute() && root.to_str().is_some(), root)?;
    directory(root, ns)?;
    let dot = root.join(".git");
    let common = if fs::symlink_metadata(&dot)?.is_dir() {
        dot
    } else {
        let pointer = line(&dot, ns)?;
        let git = Path::new(pointer.strip_prefix("gitdir: ").unwrap_or(""));
        check(git.is_absolute(), &dot)?;
        directory(git, ns)?;
        let peers = git.parent().ok_or_else(|| super::invalid(git))?;
        check(peers.ends_with("worktrees"), peers)?;
        directory(peers, ns)?;
        let common = peers.parent().ok_or_else(|| super::invalid(peers))?;
        check(common.ends_with(".git"), common)?;
        check(line(&git.join("commondir"), ns)? == "../..", git)?;
        check(
            Path::new(&line(&git.join("gitdir"), ns)?).as_os_str() == dot.as_os_str(),
            git,
        )?;
        line(&git.join("HEAD"), ns)?;
        common.to_owned()
    };
    validate(&common, ns)?;
    // The bounded, unambiguous layout above must match the store reader's clone.
    check(
        layout::resolve_common_dir(root)?.as_ref() == Some(&common),
        root,
    )?;
    Ok(common)
}

pub(super) fn validate(common: &Path, ns: Namespace) -> io::Result<()> {
    directory(common.parent().ok_or_else(|| super::invalid(common))?, ns)?;
    directory(common, ns)?;
    // Git follows this redirect even for a directory-valued .git; layout does not.
    check(
        super::optional(&common.join("commondir"))?.is_none(),
        common,
    )?;
    directory(&common.join("objects"), ns)?;
    directory(&common.join("refs"), ns)?;
    let head = line(&common.join("HEAD"), ns)?;
    check(
        head.starts_with("ref: refs/") || crate::primitives::git_oid(head.as_bytes()),
        common,
    )
}

impl super::Scratch {
    /// A retained hook location can be the main root or a linked worktree.
    /// The caller validates the candidate (including the backlink) before use.
    pub(crate) fn find_worktree<T>(
        &self,
        by: std::time::Instant,
        candidate: impl Fn(&Path) -> Option<T>,
    ) -> Option<T> {
        if let Some(main) = candidate(self.common.parent()?) {
            return Some(main);
        }
        let peers = self.common.join("worktrees");
        directory(&peers, self.ns).ok()?;
        fs::read_dir(peers)
            .ok()?
            .take_while(|_| std::time::Instant::now() < by)
            .find_map(|entry| {
                let admin = entry.ok()?.path();
                directory(&admin, self.ns).ok()?;
                let dot = line(&admin.join("gitdir"), self.ns).ok()?;
                let dot = Path::new(&dot);
                if !dot.is_absolute() || !dot.ends_with(".git") {
                    return None;
                }
                candidate(dot.parent()?)
            })
    }
}
