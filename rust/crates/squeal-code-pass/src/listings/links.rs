//! The watcher's one-level directory-link walk. Git sees the link itself, never
//! its children. The outer link's ignore class applies to the whole subtree.

use super::{byte_names, git, text_name};
use std::collections::HashSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Files and symlinks below top-level directory links observed by the watcher.
/// A sibling directory is allowed, but not a different checkout or a parent of the root.
pub fn linked_files(root: &Path, paths: &[&str], extra: &[&str]) -> io::Result<Vec<PathBuf>> {
    let root = root.canonicalize()?;
    let mut links = Vec::new();
    let mut seen = HashSet::new();
    for &path in paths {
        if observed_target(&root, Path::new(path))? && seen.insert(path) {
            links.push(path);
        }
    }
    if links.is_empty() {
        return Ok(Vec::new());
    }
    let scratch = scratch_dir(&root)?;
    let result = observed_files(&root, &scratch, &mut links, extra);
    fs::remove_dir_all(&scratch)?;
    result
}

fn observed_files(
    root: &Path,
    scratch: &Path,
    links: &mut Vec<&str>,
    extra: &[&str],
) -> io::Result<Vec<PathBuf>> {
    let ignored = git::check_ignore(root, scratch, links, None)?;
    links.retain(|p| !ignored.contains(*p));
    if links.is_empty() {
        return Ok(Vec::new());
    }
    let ignored = git::ignored_as_directories(root, scratch, links)?;
    links.retain(|p| !ignored.contains(*p));
    if links.is_empty() {
        return Ok(Vec::new());
    }
    let excluded = exclusions(root, scratch)?;
    let extra: HashSet<_> = extra.iter().map(Path::new).collect();
    let mut files = Vec::new();
    for &link in links.iter() {
        let mut pending = vec![PathBuf::from(link)];
        while let Some(dir) = pending.pop() {
            let Some(entries) = if_present(fs::read_dir(root.join(&dir)))? else {
                continue;
            };
            let mut entries = entries.collect::<io::Result<Vec<_>>>()?;
            entries.sort_by_cached_key(|e| e.file_name());
            for entry in entries {
                if entry.file_name() == ".git" {
                    continue;
                }
                let path = dir.join(entry.file_name());
                if !extra.contains(path.as_path()) && path.ancestors().any(|p| excluded.contains(p))
                {
                    continue;
                }
                if !entry.file_type()?.is_dir() {
                    // A link inside the target is itself a file, never another walk.
                    files.push(path);
                } else if !in_other_repository(root, &root.join(&path))? {
                    pending.push(path);
                }
            }
        }
    }
    Ok(files)
}

fn observed_target(root: &Path, path: &Path) -> io::Result<bool> {
    if path
        .components()
        .any(|p| !matches!(p, Component::Normal(name) if name != ".git"))
    {
        return Ok(false);
    }
    let abs = root.join(path);
    let target = match fs::symlink_metadata(&abs) {
        Ok(stat) if stat.is_symlink() => fs::metadata(&abs),
        Ok(_) => return Ok(false),
        Err(e) => Err(e),
    };
    // ErrorKind::FilesystemLoop is not stable. ELOOP differs across our Unix targets.
    const ELOOP: i32 = if cfg!(target_os = "macos") { 62 } else { 40 };
    if matches!(&target, Err(e) if e.raw_os_error() == Some(ELOOP))
        || !if_present(target)?.is_some_and(|stat| stat.is_dir())
    {
        return Ok(false);
    }
    for parent in path.ancestors().skip(1) {
        if if_present(fs::symlink_metadata(root.join(parent)))?.is_some_and(|m| m.is_symlink()) {
            return Ok(false);
        }
    }
    let Some(target) = if_present(abs.canonicalize())? else {
        return Ok(false);
    };
    Ok(!root.starts_with(&target) && !in_other_repository(root, &target)?)
}

fn in_other_repository(root: &Path, target: &Path) -> io::Result<bool> {
    for dir in target.ancestors().take_while(|dir| !root.starts_with(dir)) {
        if has_git_entry(dir)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn has_git_entry(dir: &Path) -> io::Result<bool> {
    Ok(if_present(fs::symlink_metadata(dir.join(".git")))?.is_some())
}

pub(super) fn if_present<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(e)
            if matches!(
                e.kind(),
                ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::IsADirectory
            ) =>
        {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

// A fresh private directory per call avoids sharing a mutable scratch tree
// between keepers. Never reuse an existing directory, even after a crash.
fn scratch_dir(root: &Path) -> io::Result<PathBuf> {
    let temp = std::env::temp_dir().canonicalize()?;
    if temp.starts_with(root) {
        return Err(io::Error::other(
            "link scratch directory must be outside the worktree",
        ));
    }
    static NEXT: AtomicU64 = AtomicU64::new(0);
    loop {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = temp.join(format!("squeal-links-{}-{id}", std::process::id()));
        match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

// As in buildWatchSpec, a directory with only ignored files may still accept a new file.
fn exclusions(root: &Path, scratch: &Path) -> io::Result<HashSet<PathBuf>> {
    let ignored = git::read(
        root,
        &[
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
        ],
    )?;
    let mut dirs = Vec::new();
    let mut excluded = HashSet::from([PathBuf::from(".git")]);
    for path in byte_names(&ignored).into_iter().filter_map(text_name) {
        if let Some(dir) = path.strip_suffix('/') {
            dirs.push(dir);
        } else {
            excluded.insert(path.into());
        }
    }
    excluded.extend(
        git::check_ignore(root, scratch, &dirs, None)?
            .into_iter()
            .map(PathBuf::from),
    );
    let status = git::read(
        root,
        &[
            "--no-optional-locks",
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=all",
            "--no-renames",
            "--ignore-submodules=all",
        ],
    )?;
    for entry in byte_names(&status).into_iter().filter_map(text_name) {
        if let Some(dir) = entry.get(3..).and_then(|p| p.strip_suffix('/')) {
            excluded.insert(dir.into());
        }
    }
    let modules = git::read(
        root,
        &[
            "config",
            "-z",
            "--file",
            ".gitmodules",
            "--get-regexp",
            r"^submodule\..*\.path$",
        ],
    )?;
    for entry in byte_names(&modules).into_iter().filter_map(text_name) {
        if let Some((_, path)) = entry.split_once('\n')
            && !path.is_empty()
            && has_git_entry(&root.join(path))?
        {
            excluded.insert(path.into());
        }
    }
    Ok(excluded)
}
