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
    inspect_at(root, path).map_err(|e| io::Error::new(e.kind(), format!("inspect {path:?}: {e}")))
}

fn inspect_at(root: &Path, path: &Path) -> io::Result<Entry> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let mut dir = fs::open(root, flags, Mode::empty())?;
    let mut parts = path.iter().peekable();
    while let Some(part) = parts.next() {
        if part == ".git" {
            return Ok(Entry::Outside);
        }
        let stat = match fs::statat(&dir, part, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(s) => s,
            Err(Errno::NOENT) => return Ok(Entry::Missing),
            Err(e) => return Err(e.into()),
        };
        match FileType::from_raw_mode(stat.st_mode) {
            FileType::Directory => {
                dir = fs::openat(&dir, part, flags, Mode::empty())?;
                match fs::statat(&dir, ".git", AtFlags::SYMLINK_NOFOLLOW) {
                    Ok(_) => return Ok(Entry::Outside),
                    Err(Errno::NOENT) => (),
                    Err(e) => return Err(e.into()),
                }
            }
            FileType::Symlink if parts.peek().is_some() => return Ok(Entry::Outside),
            _ if parts.peek().is_some() => return Ok(Entry::Missing),
            FileType::Symlink => return Ok(Entry::Link),
            FileType::RegularFile => {
                return Ok(Entry::File((stat.st_nlink > 1).then_some(stat.st_ino)));
            }
            _ => return Ok(Entry::Other),
        }
    }
    Ok(Entry::Directory(dir))
}
