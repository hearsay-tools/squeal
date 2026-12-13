//! Accept conventional git-init/clone roots and git worktree add siblings only.
//! A .git pointer by itself is not evidence that the clone registered this root.

use super::{check, owner, text};
use squeal_store::layout;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub(super) fn directory(path: &Path) -> io::Result<fs::Metadata> {
    let stat = fs::symlink_metadata(path)?;
    check(
        stat.is_dir()
            && owner(&stat)
            && stat.mode() & 0o022 == 0
            && path.as_os_str() == fs::canonicalize(path)?.as_os_str(),
        path,
    )?;
    Ok(stat)
}

fn line(path: &Path) -> io::Result<String> {
    let stat = fs::symlink_metadata(path)?;
    check(stat.mode() & 0o022 == 0, path)?;
    let value = text(path, 8192)?;
    let value = value.strip_suffix('\n').unwrap_or(&value);
    check(
        !value.is_empty() && !value.contains(['\n', '\r', '\0']),
        path,
    )?;
    Ok(value.to_owned())
}

pub(super) fn common(root: &Path) -> io::Result<PathBuf> {
    check(root.is_absolute() && root.to_str().is_some(), root)?;
    directory(root)?;
    let dot = root.join(".git");
    let common = if fs::symlink_metadata(&dot)?.is_dir() {
        dot
    } else {
        let pointer = line(&dot)?;
        let git = Path::new(pointer.strip_prefix("gitdir: ").unwrap_or(""));
        check(git.is_absolute(), &dot)?;
        directory(git)?;
        let peers = git.parent().ok_or_else(|| super::invalid(git))?;
        check(peers.ends_with("worktrees"), peers)?;
        directory(peers)?;
        let common = peers.parent().ok_or_else(|| super::invalid(peers))?;
        check(common.ends_with(".git"), common)?;
        check(line(&git.join("commondir"))? == "../..", git)?;
        check(
            Path::new(&line(&git.join("gitdir"))?).as_os_str() == dot.as_os_str(),
            git,
        )?;
        line(&git.join("HEAD"))?;
        common.to_owned()
    };
    validate(&common)?;
    // The bounded, unambiguous layout above must match the store reader's clone.
    check(
        layout::resolve_common_dir(root)?.as_ref() == Some(&common),
        root,
    )?;
    Ok(common)
}

pub(super) fn validate(common: &Path) -> io::Result<()> {
    directory(common.parent().ok_or_else(|| super::invalid(common))?)?;
    directory(common)?;
    // Git follows this redirect even for a directory-valued .git; layout does not.
    check(
        super::optional(&common.join("commondir"))?.is_none(),
        common,
    )?;
    directory(&common.join("objects"))?;
    directory(&common.join("refs"))?;
    let head = line(&common.join("HEAD"))?;
    check(
        head.starts_with("ref: refs/")
            || (matches!(head.len(), 40 | 64) && head.bytes().all(|b| b.is_ascii_hexdigit())),
        common,
    )
}
