//! Resolve one component at a time under a pinned worktree. No open follows
//! a symlink, including after a rename between a stat and an open.
use super::{PatchPaths, changed};
use rustix::fs::{AtFlags, FileType, Mode, OFlags, Stat, open, openat, readlinkat, statat};
use rustix::io::Errno;
use std::{
    ffi::{OsStr, OsString},
    io,
    os::{fd::OwnedFd, unix::ffi::OsStrExt},
    path::{Path, PathBuf},
};

pub(super) const READ: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK)
    .union(OFlags::NOFOLLOW);
pub(super) const DIRECTORY: OFlags = READ.union(OFlags::DIRECTORY);

pub(super) struct Root {
    path: PathBuf,
    fd: OwnedFd,
}

fn escape() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "install path escapes worktree",
    )
}

// Even when a component is missing, a link ending in e.g. missing/../../../x
// must not silently switch from absent to an escape after the next install.
fn absent(
    depth: usize,
    rest: &[OsString],
    error: Errno,
    trace: Option<&mut PatchPaths>,
) -> io::Error {
    // Depth only rejects escapes. It cannot prove a physical prefix for
    // the suffix: even without `..` it may traverse another link.
    if let Some(paths) = trace {
        paths.unbounded |= !rest.is_empty();
    }
    let mut depth = depth + 1;
    for name in rest.iter().rev() {
        match name.as_bytes() {
            b"." | b"" => (),
            b".." if depth == 0 => return escape(),
            b".." => depth -= 1,
            _ => depth += 1,
        }
    }
    error.into()
}

fn parts(path: &Path) -> impl Iterator<Item = OsString> + '_ {
    path.as_os_str()
        .as_bytes()
        .rsplit(|b| *b == b'/')
        .map(|s| OsStr::from_bytes(s).to_owned())
}

impl Root {
    pub fn new(path: &Path) -> io::Result<Self> {
        if !path.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected absolute worktree root",
            ));
        }
        Ok(Self {
            path: path.into(),
            fd: open(path, DIRECTORY, Mode::empty())?,
        })
    }

    pub fn at<T>(
        &self,
        path: &str,
        follow: bool,
        action: impl FnOnce(&OwnedFd, &OsStr, Stat) -> io::Result<T>,
    ) -> io::Result<T> {
        self.walk(path, follow, None, action)
    }

    // Trace patch membership on the same descriptor walk that proves identity.
    // The logical name passed to the key encoder never changes.
    pub(super) fn walk<T>(
        &self,
        path: &str,
        follow: bool,
        mut trace: Option<&mut PatchPaths>,
        action: impl FnOnce(&OwnedFd, &OsStr, Stat) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut physical = PathBuf::new();
        if !path.is_empty() {
            crate::paths::validate(path.as_bytes())?;
        }
        let mut pending: Vec<_> = parts(Path::new(path)).collect();
        let mut dirs = Vec::new();
        let mut hops: u8 = 40;
        while let Some(name) = pending.pop() {
            match name.as_bytes() {
                b"" | b"." => continue,
                b".." => {
                    dirs.pop().ok_or_else(escape)?;
                    physical.pop();
                    continue;
                }
                _ => (),
            }
            let parent = dirs.last().unwrap_or(&self.fd);
            let stat = match statat(parent, &name, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(stat) => stat,
                Err(Errno::NOENT) => {
                    if let Some(paths) = &mut trace {
                        paths.subtrees.insert(physical.join(name));
                    }
                    return Err(absent(dirs.len(), &pending, Errno::NOENT, trace));
                }
                Err(e) => return Err(e.into()),
            };
            let kind = FileType::from_raw_mode(stat.st_mode);
            if let Some(paths) = &mut trace {
                // Match intermediate directories exactly, not their other children.
                // A link or file can itself be replaced by a directory.
                if kind == FileType::Directory && !pending.is_empty() {
                    paths.components.insert(physical.join(&name));
                } else {
                    paths.subtrees.insert(physical.join(&name));
                }
            }
            if kind == FileType::Symlink && (follow || !pending.is_empty()) {
                hops = hops.checked_sub(1).ok_or(Errno::LOOP)?;
                let link = readlinkat(parent, &name, Vec::new()).map_err(|e| changed(e.into()))?;
                let target = Path::new(OsStr::from_bytes(link.as_bytes()));
                let relative = if target.is_absolute() {
                    dirs.clear();
                    physical.clear();
                    target.strip_prefix(&self.path).map_err(|_| escape())?
                } else {
                    target
                };
                pending.extend(parts(relative));
            } else if pending.is_empty() {
                return action(parent, &name, stat);
            } else if kind == FileType::Directory {
                let dir = openat(parent, &name, DIRECTORY, Mode::empty())
                    .map_err(|e| changed(e.into()))?;
                if trace.is_some() {
                    physical.push(name);
                }
                dirs.push(dir);
            } else {
                return Err(absent(dirs.len(), &pending, Errno::NOTDIR, trace));
            }
        }
        if let Some(paths) = trace {
            paths.subtrees.insert(physical);
        }
        let dir = dirs.last().unwrap_or(&self.fd);
        action(dir, OsStr::new("."), rustix::fs::fstat(dir)?)
    }
}
