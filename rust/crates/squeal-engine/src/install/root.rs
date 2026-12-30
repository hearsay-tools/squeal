//! Resolve one component at a time under a pinned worktree. No open follows
//! a symlink, including after a rename between a stat and an open. Only a link
//! in or at a `node_modules` may leave the worktree (032-603).
use super::{PatchPaths, changed};
use rustix::fs::{AtFlags, FileType, Mode, OFlags, Stat, open, openat, readlinkat, statat};
use rustix::io::Errno;
use std::{
    cell::OnceCell,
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

/// A folder on the way to packages outside may be closed to listing (`0711`).
#[cfg(target_os = "linux")]
pub(super) const SEARCH: OFlags = DIRECTORY.union(OFlags::PATH);
#[cfg(not(target_os = "linux"))]
pub(super) const SEARCH: OFlags = DIRECTORY;

pub(super) struct Root {
    path: PathBuf,
    fd: OwnedFd,
    /// `/`, once a link has led out of the worktree.
    top: OnceCell<OwnedFd>,
    #[cfg(test)]
    pub stepwise: bool,
}

/// The folder of a path without a link in it, in one call. An install has
/// thousands of paths, and a step each for their folders was most of the time
/// of a comparison (032-1066). None without the call, at a link or a name that
/// is not there: the steps then find out which.
#[cfg(target_os = "linux")]
pub(super) fn straight(from: &OwnedFd, rest: &[OsString], flags: OFlags) -> Option<OwnedFd> {
    let plain = |name: &OsString| !matches!(name.as_bytes(), b"" | b"." | b"..");
    let (_, folders) = rest.split_first()?;
    if folders.len() < 2 || !rest.iter().all(plain) {
        return None;
    }
    let path: PathBuf = folders.iter().rev().collect();
    folder(from, &path, flags)
}

#[cfg(target_os = "linux")]
fn folder(from: &OwnedFd, path: &Path, flags: OFlags) -> Option<OwnedFd> {
    use rustix::fs::{ResolveFlags, openat2};
    // The call refuses a flag that says nothing for a folder.
    let flags = flags.difference(OFlags::NONBLOCK);
    openat2(from, path, flags, Mode::empty(), ResolveFlags::NO_SYMLINKS).ok()
}
#[cfg(not(target_os = "linux"))]
fn straight(_: &OwnedFd, _: &[OsString], _: OFlags) -> Option<OwnedFd> {
    None
}

fn direct(dir: &OwnedFd, leaf: &OsStr, follow: bool) -> Option<Stat> {
    let stat = statat(dir, leaf, AtFlags::SYMLINK_NOFOLLOW).ok()?;
    if follow && FileType::from_raw_mode(stat.st_mode) == FileType::Symlink {
        return None;
    }
    Some(stat)
}

#[derive(Debug)]
struct Escape;
impl std::fmt::Display for Escape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("install path escapes worktree")
    }
}
impl std::error::Error for Escape {}

fn escape() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, Escape)
}

pub(super) fn escapes(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|e| e.is::<Escape>())
}

// Even when a component is missing, a link ending in e.g. missing/../../../x
// must not silently switch from absent to an escape after the next install.
// Without a depth there is no escape: the walk may leave the worktree.
fn absent(
    depth: Option<usize>,
    rest: &[OsString],
    error: Errno,
    trace: Option<&mut PatchPaths>,
) -> io::Error {
    // Depth only rejects escapes. It cannot prove a physical prefix for
    // the suffix: even without `..` it may traverse another link.
    if let Some(paths) = trace {
        paths.unbounded |= !rest.is_empty();
    }
    let Some(mut depth) = depth.map(|d| d + 1) else {
        return error.into();
    };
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

#[cfg(all(test, target_os = "linux"))]
thread_local! {
    pub(super) static SPLITS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn parts(path: &Path) -> impl Iterator<Item = OsString> + '_ {
    #[cfg(all(test, target_os = "linux"))]
    SPLITS.set(SPLITS.get() + 1);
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
            top: OnceCell::new(),
            #[cfg(test)]
            stepwise: false,
        })
    }

    /// Packages may be anywhere, as for Node. Nothing else is read out there, and
    /// what a patch directory leads to has no name in the worktree.
    fn leave(&self, modules: bool, trace: Option<&mut PatchPaths>) -> io::Result<&OwnedFd> {
        if !modules {
            return Err(escape());
        }
        if let Some(paths) = trace {
            paths.unbounded = true;
        }
        if let Some(top) = self.top.get() {
            return Ok(top);
        }
        let top = open("/", SEARCH, Mode::empty())?;
        Ok(self.top.get_or_init(|| top))
    }

    fn search(&self, outside: bool) -> OFlags {
        if outside || self.path == Path::new("/") {
            SEARCH
        } else {
            DIRECTORY
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn join(&self, path: &str) -> PathBuf {
        self.path.join(path)
    }

    pub fn at<T>(
        &self,
        path: &str,
        follow: bool,
        action: impl FnOnce(&OwnedFd, &OsStr, Stat) -> io::Result<T>,
    ) -> io::Result<T> {
        self.walk(path, follow, None, None, action)
    }

    // Trace patch membership on the same descriptor walk that proves identity.
    // The logical name passed to the key encoder never changes.
    pub(super) fn walk<T>(
        &self,
        path: &str,
        follow: bool,
        mut trace: Option<&mut PatchPaths>,
        missing: Option<&mut String>,
        action: impl FnOnce(&OwnedFd, &OsStr, Stat) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut physical = PathBuf::new();
        if !path.is_empty() {
            crate::paths::validate(path.as_bytes())?;
        }
        let jumps = trace.is_none();
        #[cfg(test)]
        let jumps = jumps && !self.stepwise;
        // The validated initial name already has the exact bytes that
        // `straight` would reassemble from its parts. Borrow them until a
        // link or a failed lookup actually needs the component stack.
        #[cfg(target_os = "linux")]
        if jumps
            && let Some((parent, name)) = path.rsplit_once('/')
            && parent.contains('/')
            && let Some(dir) = folder(&self.fd, Path::new(parent), self.search(false))
            && let Some(stat) = direct(&dir, OsStr::new(name), follow)
        {
            return action(&dir, OsStr::new(name), stat);
        }
        let mut pending: Vec<_> = parts(Path::new(path)).collect();
        let mut dirs = Vec::new();
        const MAX_LINKS: u8 = 40;
        let mut hops = MAX_LINKS;
        let mut modules = false;
        // `/`, once a link has led out of the worktree.
        let mut outside = None;
        // Try again after each link, from where it leads to.
        let mut jump = false;
        while let Some(name) = pending.pop() {
            match name.as_bytes() {
                b"" | b"." => continue,
                b".." => {
                    if dirs.pop().is_none() && outside.is_none() {
                        outside = Some(self.leave(modules, trace.as_deref_mut())?);
                        pending.push(name);
                        pending.extend(parts(&self.path));
                    }
                    physical.pop();
                    continue;
                }
                b"node_modules" => modules = true,
                _ => (),
            }
            let parent = dirs.last().or(outside).unwrap_or(&self.fd);
            if std::mem::take(&mut jump) {
                pending.push(name.clone());
                let dir = straight(parent, &pending, self.search(outside.is_some()));
                let leaf = &pending[0];
                if let Some(dir) = dir
                    && let Some(stat) = direct(&dir, leaf, follow)
                {
                    return action(&dir, leaf, stat);
                }
                pending.pop();
            }
            let stat = match statat(parent, &name, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(stat) => stat,
                Err(Errno::NOENT) => {
                    // Until the first link, depth counts components in the
                    // validated name. Only a missing parent proves a subtree.
                    if hops == MAX_LINKS
                        && let Some(prefix) = missing
                        && let Some((slash, _)) = path.match_indices('/').nth(dirs.len())
                    {
                        prefix.push_str(&path[..=slash]);
                    }
                    if let Some(paths) = &mut trace {
                        paths.subtrees.insert(physical.join(name));
                    }
                    let depth = (!modules).then_some(dirs.len());
                    return Err(absent(depth, &pending, Errno::NOENT, trace));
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
                    match target.strip_prefix(&self.path) {
                        Ok(inside) if outside.is_none() => inside,
                        _ => {
                            if outside.is_none() {
                                outside = Some(self.leave(modules, trace.as_deref_mut())?);
                            }
                            target
                        }
                    }
                } else {
                    target
                };
                pending.extend(parts(relative));
                jump = jumps;
            } else if pending.is_empty() {
                return action(parent, &name, stat);
            } else if kind == FileType::Directory {
                let flags = self.search(outside.is_some());
                let dir =
                    openat(parent, &name, flags, Mode::empty()).map_err(|e| changed(e.into()))?;
                if trace.is_some() {
                    physical.push(name);
                }
                dirs.push(dir);
            } else {
                let depth = (!modules).then_some(dirs.len());
                return Err(absent(depth, &pending, Errno::NOTDIR, trace));
            }
        }
        if let Some(paths) = trace {
            paths.subtrees.insert(physical);
        }
        let dir = dirs.last().or(outside).unwrap_or(&self.fd);
        action(dir, OsStr::new("."), rustix::fs::fstat(dir)?)
    }
}
