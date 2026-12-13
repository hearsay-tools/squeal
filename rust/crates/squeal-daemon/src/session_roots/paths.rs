use super::require;
use squeal_store::layout;
use std::{
    io,
    path::{Path, PathBuf},
};

const MAX_PATH: usize = 4096;

pub(super) fn canonical(path: &Path) -> io::Result<()> {
    require(path.is_absolute() && path.as_os_str().len() <= MAX_PATH && path.to_str().is_some())?;
    require(layout::normalize(path).as_os_str() == path.as_os_str())?;
    directories(path)?;
    require(path.canonicalize()?.as_os_str() == path.as_os_str())
}

// Walk from the top so a symlink is rejected before probing through it.
fn directories(path: &Path) -> io::Result<()> {
    for parent in path.ancestors().collect::<Vec<_>>().into_iter().rev() {
        match parent.symlink_metadata() {
            Ok(m) => require(m.is_dir())?,
            // As in findWorktreeRoot, a missing suffix still selects an existing
            // ancestor. canonical() separately requires the complete path.
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(super) fn resolve(entry: &Path, path: &Path) -> io::Result<PathBuf> {
    require(
        !path.as_os_str().is_empty()
            && path.as_os_str().len() <= MAX_PATH
            && path.to_str().is_some_and(|s| !s.contains('\0')),
    )?;
    let dir = layout::normalize(&entry.join(path));
    require(dir.is_absolute() && dir.as_os_str().len() <= MAX_PATH)?;
    directories(&dir)?;
    Ok(dir)
}

/// A nested .git, even an invalid one, prevents falling back to an outer registration.
pub(super) fn nearest(path: &Path) -> io::Result<Option<&Path>> {
    for dir in path.ancestors() {
        match dir.join(".git").symlink_metadata() {
            Ok(_) => return Ok(Some(dir)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
    }
    Ok(None)
}
