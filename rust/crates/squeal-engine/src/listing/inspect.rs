//! No-follow directory descent, including on extra inputs that bypass ignores.
use crate::revision::FileStat;
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags, Stat};
use rustix::io::Errno;
use std::{
    collections::HashMap,
    ffi::OsStr,
    io,
    os::fd::OwnedFd,
    path::{Path, PathBuf},
};

pub(super) enum Entry {
    Missing,
    Outside,
    File(FileStat, bool),
    Link(FileStat),
    Directory(OwnedFd),
    Other,
}

const FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::CLOEXEC)
    .union(OFlags::NOFOLLOW);
const NOFOLLOW: AtFlags = AtFlags::SYMLINK_NOFOLLOW;

pub(super) struct Root {
    pub(super) fd: OwnedFd,
    before: Stat,
}
impl Root {
    pub fn open(path: &Path) -> io::Result<Self> {
        let fd = fs::open(path, FLAGS, Mode::empty())?;
        Ok(Self {
            before: fs::fstat(&fd)?,
            fd,
        })
    }

    // Directory views deliberately re-resolve descendants for the second read.
    pub fn inspect(&self, path: &Path) -> io::Result<Entry> {
        let mut child = None;
        let mut parts = path.iter().peekable();
        while let Some(part) = parts.next() {
            let dir = child.as_ref().unwrap_or(&self.fd);
            if parts.peek().is_none() {
                return leaf(dir, part);
            }
            match descend(dir, part)? {
                Entry::Directory(fd) => child = Some(fd),
                boundary => return Ok(boundary),
            }
        }
        Ok(Entry::Directory(fs::openat(
            &self.fd,
            ".",
            FLAGS,
            Mode::empty(),
        )?))
    }

    pub fn verify(&self, path: &Path) -> io::Result<()> {
        verify(&self.before, fs::statat(fs::CWD, path, NOFOLLOW))
    }
}

fn leaf(dir: &OwnedFd, part: &OsStr) -> io::Result<Entry> {
    if part == ".git" {
        return Ok(Entry::Outside);
    }
    let stat = match fs::statat(dir, part, NOFOLLOW) {
        Ok(s) => s,
        Err(Errno::NOENT) => return Ok(Entry::Missing),
        Err(e) => return Err(e.into()),
    };
    Ok(match FileType::from_raw_mode(stat.st_mode) {
        FileType::Directory => match descend(dir, part)? {
            Entry::Missing => return Err(moved()),
            entry => entry,
        },
        FileType::Symlink => Entry::Link(FileStat::from_disk(&stat)?),
        FileType::RegularFile => Entry::File(FileStat::from_disk(&stat)?, stat.st_nlink > 1),
        _ => Entry::Other,
    })
}

fn descend(dir: &OwnedFd, part: &OsStr) -> io::Result<Entry> {
    if part == ".git" {
        return Ok(Entry::Outside);
    }
    let next = match fs::openat(dir, part, FLAGS, Mode::empty()) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(Entry::Missing),
        Err(Errno::NOTDIR | Errno::LOOP) => {
            return match fs::statat(dir, part, NOFOLLOW) {
                Ok(s) => match FileType::from_raw_mode(s.st_mode) {
                    FileType::Symlink => Ok(Entry::Outside),
                    FileType::Directory => Err(moved()),
                    _ => Ok(Entry::Missing),
                },
                Err(Errno::NOENT) => Ok(Entry::Missing),
                Err(e) => Err(e.into()),
            };
        }
        Err(e) => return Err(e.into()),
    };
    match fs::statat(&next, ".git", NOFOLLOW) {
        Ok(_) => Ok(Entry::Outside),
        Err(Errno::NOENT) => Ok(Entry::Directory(next)),
        Err(e) => Err(e.into()),
    }
}

fn moved() -> io::Error {
    io::Error::new(
        io::ErrorKind::WouldBlock,
        "directory changed during inspection",
    )
}

fn verify(a: &Stat, result: rustix::io::Result<Stat>) -> io::Result<()> {
    let b = match result {
        Ok(stat) => stat,
        Err(Errno::NOENT | Errno::NOTDIR | Errno::LOOP) => return Err(moved()),
        Err(e) => return Err(e.into()),
    };
    if !FileType::from_raw_mode(b.st_mode).is_dir()
        || a.st_dev != b.st_dev
        || a.st_ino != b.st_ino
        || a.st_mtime != b.st_mtime
        || a.st_mtime_nsec != b.st_mtime_nsec
        || a.st_ctime != b.st_ctime
        || a.st_ctime_nsec != b.st_ctime_nsec
    {
        return Err(moved());
    }
    Ok(())
}

// Pin common prefixes through hashing. Bound descriptor use on wide trees:
// evicted groups retain their stamps, never a proof from a closed handle.
#[derive(Default)]
pub(super) struct Walk {
    dirs: HashMap<PathBuf, (OwnedFd, Stat)>,
    closed: HashMap<PathBuf, Stat>,
}
impl Walk {
    pub fn inspect(&mut self, root: &Root, path: &Path) -> io::Result<Entry> {
        self.inspect_at(root, path)
            .map_err(|e| io::Error::new(e.kind(), format!("inspect {path:?}: {e}")))
    }

    fn inspect_at(&mut self, root: &Root, path: &Path) -> io::Result<Entry> {
        let parent = path.parent().unwrap();
        let name = path.file_name().unwrap();
        if parent.as_os_str().is_empty() {
            return leaf(&root.fd, name);
        }
        if let Some((dir, _)) = self.dirs.get(parent) {
            return leaf(dir, name);
        }
        if self.dirs.len() >= 128 {
            for (path, (_, stat)) in self.dirs.drain() {
                self.closed.insert(path, stat);
            }
        }
        let mut prefix = PathBuf::new();
        for part in parent {
            let dir = self.dirs.get(&prefix).map_or(&root.fd, |(fd, _)| fd);
            prefix.push(part);
            if self.dirs.contains_key(&prefix) {
                continue;
            }
            match descend(dir, part)? {
                Entry::Directory(fd) => {
                    let stat = fs::fstat(&fd)?;
                    if let Some(before) = self.closed.remove(&prefix) {
                        verify(&before, Ok(stat))?;
                    }
                    self.dirs.insert(prefix.clone(), (fd, stat));
                }
                boundary => return Ok(boundary),
            }
        }
        leaf(&self.dirs[parent].0, name)
    }

    // Check each edge against its pinned parent, not just fstat on a possibly
    // renamed fd. Recheck markers too: one could appear before the first fstat.
    pub fn verify(self, root: &Root) -> io::Result<()> {
        for (path, before) in self.closed {
            let Entry::Directory(fd) = root.inspect(&path)? else {
                return Err(moved());
            };
            verify(&before, fs::fstat(fd))?;
        }
        for (path, (fd, before)) in &self.dirs {
            let parent = self
                .dirs
                .get(path.parent().unwrap())
                .map_or(&root.fd, |(fd, _)| fd);
            verify(
                before,
                fs::statat(parent, path.file_name().unwrap(), NOFOLLOW),
            )?;
            match fs::statat(fd, ".git", NOFOLLOW) {
                Err(Errno::NOENT) => (),
                Ok(_) => return Err(moved()),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
}
