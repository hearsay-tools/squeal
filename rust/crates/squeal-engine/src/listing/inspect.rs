//! No-follow directory descent, including on extra inputs that bypass ignores.
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;
use std::{io, os::fd::OwnedFd, path::Path};

pub(super) enum Entry {
    Missing,
    Outside,
    File(Option<u64>),
    Link,
    Directory(OwnedFd),
    Other,
}

pub(super) fn inspect(root: &Path, path: &Path) -> io::Result<Entry> {
    Root::open(root)?.inspect(path)
}

const FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::CLOEXEC)
    .union(OFlags::NOFOLLOW);

// Pin only the root for a pass. Re-resolve every descendant and nested
// checkout marker so an ancestor replacement cannot reuse a stale fd.
pub(super) struct Root(OwnedFd);
impl Root {
    pub fn open(path: &Path) -> io::Result<Self> {
        fs::open(path, FLAGS, Mode::empty())
            .map(Self)
            .map_err(Into::into)
    }
    pub fn inspect(&self, path: &Path) -> io::Result<Entry> {
        self.inspect_at(path)
            .map_err(|e| io::Error::new(e.kind(), format!("inspect {path:?}: {e}")))
    }
    fn inspect_at(&self, path: &Path) -> io::Result<Entry> {
        let mut child = None;
        let mut parts = path.iter().peekable();
        while let Some(part) = parts.next() {
            if part == ".git" {
                return Ok(Entry::Outside);
            }
            let dir = child.as_ref().unwrap_or(&self.0);
            // Opening an intermediate directory with NOFOLLOW proves its
            // kind. A separate lstat is only needed on failure (distinguish
            // a symlink boundary from a missing/non-directory parent).
            if parts.peek().is_some() {
                match descend(dir, part) {
                    Ok(Some(next)) => {
                        child = Some(next);
                        continue;
                    }
                    Ok(None) => return Ok(Entry::Outside),
                    Err(Errno::NOENT) => return Ok(Entry::Missing),
                    Err(Errno::NOTDIR | Errno::LOOP) => (),
                    Err(e) => return Err(e.into()),
                }
            }
            let stat = match fs::statat(dir, part, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(s) => s,
                Err(Errno::NOENT) => return Ok(Entry::Missing),
                Err(e) => return Err(e.into()),
            };
            match FileType::from_raw_mode(stat.st_mode) {
                FileType::Directory => match descend(dir, part)? {
                    None => return Ok(Entry::Outside),
                    Some(next) => child = Some(next),
                },
                FileType::Symlink if parts.peek().is_some() => return Ok(Entry::Outside),
                _ if parts.peek().is_some() => return Ok(Entry::Missing),
                FileType::Symlink => return Ok(Entry::Link),
                FileType::RegularFile => {
                    return Ok(Entry::File((stat.st_nlink > 1).then_some(stat.st_ino)));
                }
                _ => return Ok(Entry::Other),
            }
        }
        Ok(Entry::Directory(match child {
            Some(fd) => fd,
            None => fs::openat(&self.0, ".", FLAGS, Mode::empty())?,
        }))
    }
}

fn descend(dir: &OwnedFd, part: &std::ffi::OsStr) -> rustix::io::Result<Option<OwnedFd>> {
    let next = fs::openat(dir, part, FLAGS, Mode::empty())?;
    match fs::statat(&next, ".git", AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => Ok(None),
        Err(Errno::NOENT) => Ok(Some(next)),
        Err(e) => Err(e),
    }
}
