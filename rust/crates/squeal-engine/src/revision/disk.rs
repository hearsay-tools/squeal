//! Descriptor-relative reads. Follow *directory* links inside the worktree,
//! never the leaf. Re-resolve the parents at each stat and read.

use super::{FileStat, Source};
use crate::{install::lockfile, paths::validate};
use rustix::fs::{AtFlags, CWD, FileType, Mode, OFlags, open, openat, readlinkat, statat};
use rustix::io::Errno;
use squeal_keys::{
    files::{BlobHasher, ObjectFormat, blob_hash},
    js::stat_ms,
};
use std::{
    cell::RefCell,
    collections::HashSet,
    ffi::OsStr,
    fs::File,
    io::{self, Read},
    os::{
        fd::{AsFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
    path::{Component, Path, PathBuf},
};

const READ: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK)
    .union(OFlags::NOFOLLOW);
const DIRECTORY: OFlags = READ.union(OFlags::DIRECTORY);

#[cfg(test)]
thread_local!(pub(crate) static OPENS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

/// One step down from a pinned directory.
pub(crate) fn down(parent: &OwnedFd, name: &OsStr, flags: OFlags) -> rustix::io::Result<OwnedFd> {
    #[cfg(test)]
    OPENS.set(OPENS.get() + 1);
    openat(parent, name, flags, Mode::empty())
}

pub struct Disk<'a, C> {
    root: &'a Path,
    fd: OwnedFd,
    format: ObjectFormat,
    clock: C,
    listed: bool,
    /// Folders that this listing did not find. Each is opened once.
    gone: RefCell<HashSet<PathBuf>>,
    /// Exact inputs of a nested repository, see `through`.
    through: HashSet<PathBuf>,
}

impl<'a, C: FnMut() -> i64> Disk<'a, C> {
    /// `root` is the absolute worktree root from registration, not a cwd.
    pub fn new(root: &'a Path, format: ObjectFormat, clock: C) -> io::Result<Self> {
        if !root.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected absolute worktree root",
            ));
        }
        let fd = open(root, DIRECTORY, Mode::empty())?;
        Ok(Self {
            root,
            fd,
            format,
            clock,
            listed: false,
            gone: Default::default(),
            through: Default::default(),
        })
    }

    // Listing boundaries are stricter than ordinary in-tree link resolution.
    // Never redirect a retry through a new directory link or nested checkout.
    pub(crate) fn listed(
        root: &'a Path,
        fd: &OwnedFd,
        format: ObjectFormat,
        clock: C,
    ) -> io::Result<Self> {
        Ok(Self {
            root,
            fd: fd.try_clone()?,
            format,
            clock,
            listed: true,
            gone: Default::default(),
            through: Default::default(),
        })
    }

    /// The listing found these files in a nested repository, where a test
    /// reads them. Links stay a boundary for them, as for any other (032-767).
    pub(crate) fn through(mut self, files: HashSet<PathBuf>) -> Self {
        self.through = files;
        self
    }

    fn at<T>(
        &self,
        name: &[u8],
        read: impl FnOnce(&OwnedFd, &OsStr) -> io::Result<Option<T>>,
    ) -> io::Result<Option<T>> {
        validate(name)?;
        let path = Path::new(OsStr::from_bytes(name));
        let parent = path.parent().unwrap();
        let leaf = path.file_name().unwrap();
        // The listing holds a lockfile behind a link as absent. This look must
        // agree. The fingerprint of the install answers for it (032-603).
        if !self.listed && str::from_utf8(name).is_ok_and(lockfile) && self.linked(parent) {
            return Ok(None);
        }
        let result = if self.listed {
            if self.gone.borrow().contains(parent) {
                return Ok(None);
            }
            match self.listed_parent(parent, self.through.contains(path)) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    self.gone.borrow_mut().insert(parent.into());
                    return Ok(None);
                }
                dir => dir.and_then(|dir| read(dir.as_ref().unwrap_or(&self.fd), leaf)),
            }
        } else {
            let mut dirs = Vec::new();
            match self.walk(parent, &mut dirs, &mut 40) {
                // The listing holds a file in a folder that nobody may open as
                // absent too, and refuses its readers (032-1321).
                Err(e) if e.raw_os_error() == Some(Errno::ACCESS.raw_os_error()) => {
                    return Ok(None);
                }
                way => way.and_then(|()| read(dirs.last().unwrap_or(&self.fd), leaf)),
            }
        };
        match result {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                Ok(None)
            }
            other => other,
        }
    }

    /// Check several leaf names under one pinned worktree directory. Never
    /// follow a leaf or mistake a read error for a missing name.
    pub(crate) fn no_new_files(
        &self,
        parent: &str,
        names: &[&str],
        known: impl Fn(&str) -> bool,
    ) -> io::Result<bool> {
        let mut dirs = Vec::new();
        match self.walk(Path::new(parent), &mut dirs, &mut 40) {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(true);
            }
            result => result?,
        }
        let dir = dirs.last().unwrap_or(&self.fd);
        for &name in names {
            match statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
                Err(Errno::NOENT) => (),
                Ok(_) if known(name) => (),
                Ok(_) => return Ok(false),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(true)
    }

    /// Only ENOENT proves absence. No directory links or nested repositories.
    pub(crate) fn missing(&self, name: &str) -> bool {
        let path = Path::new(name);
        if validate(name.as_bytes()).is_err() {
            return false;
        }
        match self.listed_parent(path.parent().unwrap(), false) {
            Err(e) => e.kind() == io::ErrorKind::NotFound,
            Ok(dir) => matches!(
                statat(
                    dir.as_ref().unwrap_or(&self.fd),
                    path.file_name().unwrap(),
                    AtFlags::SYMLINK_NOFOLLOW
                ),
                Err(Errno::NOENT)
            ),
        }
    }

    fn linked(&self, dir: &Path) -> bool {
        let mut dirs = dir.ancestors().filter(|d| !d.as_os_str().is_empty());
        dirs.any(|d| {
            statat(&self.fd, d, AtFlags::SYMLINK_NOFOLLOW)
                .is_ok_and(|s| FileType::from_raw_mode(s.st_mode) == FileType::Symlink)
        })
    }

    // Validated names have no `..` and listed walks never follow links.
    // Keep only the parent needed to open the next component.
    fn listed_parent(&self, path: &Path, through: bool) -> io::Result<Option<OwnedFd>> {
        let mut current = None;
        for name in path {
            let parent = current.as_ref().unwrap_or(&self.fd);
            let next = match down(parent, name, DIRECTORY) {
                Ok(dir) => dir,
                Err(Errno::NOTDIR | Errno::LOOP) => {
                    let stat = statat(parent, name, AtFlags::SYMLINK_NOFOLLOW)?;
                    return Err(match FileType::from_raw_mode(stat.st_mode) {
                        FileType::Symlink | FileType::Directory => io::ErrorKind::WouldBlock,
                        _ => io::ErrorKind::NotADirectory,
                    }
                    .into());
                }
                Err(e) => return Err(e.into()),
            };
            match statat(&next, ".git", AtFlags::SYMLINK_NOFOLLOW) {
                Err(Errno::NOENT) => current = Some(next),
                Ok(_) if through => current = Some(next),
                Ok(_) => return Err(io::ErrorKind::WouldBlock.into()),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(current)
    }

    /// `..` in a link pops a pinned descriptor, not a filesystem parent that
    /// may have been swapped out. Even a dangling escape must fail the batch.
    fn walk(&self, path: &Path, dirs: &mut Vec<OwnedFd>, links: &mut u8) -> io::Result<()> {
        let escape = || {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "parent link escapes worktree",
            )
        };
        let relative = if path.is_absolute() {
            dirs.clear();
            path.strip_prefix(self.root).map_err(|_| escape())?
        } else {
            path
        };
        for part in relative.components() {
            let name = match part {
                Component::CurDir => continue,
                Component::ParentDir => {
                    dirs.pop().ok_or_else(escape)?;
                    continue;
                }
                Component::Normal(name) => name,
                _ => return Err(escape()),
            };
            let parent = dirs.last().unwrap_or(&self.fd);
            match openat(parent, name, DIRECTORY, Mode::empty()) {
                Ok(dir) => dirs.push(dir),
                Err(Errno::NOTDIR | Errno::LOOP) => {
                    let target = match readlinkat(parent, name, Vec::new()) {
                        Ok(link) => link,
                        Err(Errno::INVAL) => return Err(io::ErrorKind::NotADirectory.into()),
                        Err(e) => return Err(e.into()),
                    };
                    *links = links.checked_sub(1).ok_or(Errno::LOOP)?;
                    self.walk(Path::new(OsStr::from_bytes(target.as_bytes())), dirs, links)?;
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }
}

impl FileStat {
    /// Of a file or a link, not through it. `None`: there is neither.
    pub(crate) fn on_disk(path: &Path) -> io::Result<Option<Self>> {
        match rustix::fs::lstat(path) {
            Ok(s) => match FileType::from_raw_mode(s.st_mode) {
                FileType::RegularFile | FileType::Symlink => Self::from_disk(&s).map(Some),
                _ => Ok(None),
            },
            Err(Errno::NOENT | Errno::NOTDIR) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub(crate) fn from_disk(s: &rustix::fs::Stat) -> io::Result<Self> {
        // Nanoseconds are unsigned on Linux and signed on macOS.
        fn nanos(n: impl TryInto<i64>) -> io::Result<i64> {
            n.try_into()
                .map_err(|_| io::Error::other("invalid stat nanoseconds"))
        }
        Ok(Self {
            mtime_ms: stat_ms(s.st_mtime, nanos(s.st_mtime_nsec)?),
            ctime_ms: stat_ms(s.st_ctime, nanos(s.st_ctime_nsec)?),
            size: s
                .st_size
                .try_into()
                .map_err(|_| io::Error::other("negative file size"))?,
            inode: s.st_ino,
        })
    }
}

impl<C: FnMut() -> i64> Source for Disk<'_, C> {
    fn now(&mut self) -> i64 {
        (self.clock)()
    }

    fn stat(&mut self, path: &[u8]) -> io::Result<Option<FileStat>> {
        self.at(path, |dir, name| {
            let s = statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?;
            if !matches!(
                FileType::from_raw_mode(s.st_mode),
                FileType::RegularFile | FileType::Symlink
            ) {
                return Ok(None);
            }
            FileStat::from_disk(&s).map(Some)
        })
    }

    fn hash(&mut self, path: &[u8]) -> io::Result<Option<String>> {
        self.at(path, |dir, name| content(dir, Path::new(name), self.format))
    }
}

fn content(dir: impl AsFd, name: &Path, format: ObjectFormat) -> io::Result<Option<String>> {
    // A symlink can turn back into a file between openat and readlinkat.
    for attempt in 0..2 {
        let fd = match openat(&dir, name, READ, Mode::empty()) {
            Ok(fd) => fd,
            Err(Errno::LOOP) => match readlinkat(&dir, name, Vec::new()) {
                Ok(target) => return Ok(Some(blob_hash(target.as_bytes(), format))),
                Err(Errno::INVAL) if attempt == 0 => continue,
                Err(e) => return Err(e.into()),
            },
            Err(e) => return Err(e.into()),
        };
        let file = File::from(fd);
        let stat = file.metadata()?;
        if !stat.is_file() {
            return Ok(None);
        }
        return hash_reader(file, stat.len(), format).map(Some);
    }
    unreachable!("only the first open can retry")
}

/// The same for a name that leads out of the worktree, which no ledger holds.
/// None also for a file that cannot be read: Node loads no such file either.
pub(crate) fn hash_outside(root: &Path, name: &str, format: ObjectFormat) -> Option<String> {
    content(CWD, &root.join(name), format).ok().flatten()
}

/// Scheduling only. Never feed this read to the ledger. Re-resolve the
/// name through no-follow parents on both sides of the bounded read. A
/// changing size, replacement or unreadable path leaves the cut to staging.
pub(crate) fn hint_blob(
    root: &Path,
    format: ObjectFormat,
    path: &[u8],
) -> io::Result<Option<String>> {
    const LIMIT: u64 = 1024 * 1024;
    let fd = open(root, DIRECTORY, Mode::empty())?;
    let disk = Disk::listed(root, &fd, format, || 0)?;
    let regular = |s: rustix::fs::Stat| {
        if FileType::from_raw_mode(s.st_mode).is_file() {
            FileStat::from_disk(&s).map(Some)
        } else {
            Ok(None)
        }
    };
    let stat = || {
        disk.at(path, |dir, name| {
            regular(statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?)
        })
    };
    let Some(before) = stat()? else {
        return Ok(None);
    };
    if before.size > LIMIT {
        return Ok(None);
    }
    let hash = disk.at(path, |dir, name| {
        let file = openat(dir, name, READ, Mode::empty())?;
        if regular(rustix::fs::fstat(&file)?)? != Some(before) {
            return Ok(None);
        }
        hash_reader(File::from(file), before.size, format).map(Some)
    })?;
    Ok(if stat()? == Some(before) { hash } else { None })
}

/// The extra byte detects growth without following an appending writer.
fn hash_reader(input: impl Read, size: u64, format: ObjectFormat) -> io::Result<String> {
    let mut blob = BlobHasher::new(size, format);
    let mut bounded = input.take(size.checked_add(1).ok_or(io::ErrorKind::FileTooLarge)?);
    let mut buf = [0; 64 * 1024];
    loop {
        let n = bounded.read(&mut buf)?;
        if n == 0 {
            break;
        }
        blob.update(&buf[..n]);
    }
    blob.finish()
        .ok_or_else(|| io::Error::new(io::ErrorKind::WouldBlock, "size changed while hashing"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_is_bounded_and_follows_neither_parent_nor_leaf_links() {
        use std::{fs, os::unix::fs::symlink};
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        let root = tmp.join(format!("squeal-hint-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("src")).unwrap();
        fs::write(root.join("src/a"), "new").unwrap();
        let format = ObjectFormat::Sha256;
        let read = |name: &str| hint_blob(&root, format, name.as_bytes());
        assert_eq!(read("src/a").unwrap(), Some(blob_hash(b"new", format)));
        symlink("src", root.join("alias")).unwrap();
        symlink("src/a", root.join("leaf")).unwrap();
        assert!(read("alias/a").is_err());
        assert!(read("leaf").unwrap().is_none());
        assert!(read("src/gone").unwrap().is_none());
        fs::File::create(root.join("src/large"))
            .unwrap()
            .set_len(1024 * 1024 + 1)
            .unwrap();
        assert!(read("src/large").unwrap().is_none());
        fs::remove_dir_all(root).unwrap();
    }

    /// 032-686: 2,000 test files ask for a snapshot in one folder that is not there.
    #[test]
    fn a_missing_folder_is_opened_once_for_all_its_names() {
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        let root = tmp.join(format!("squeal-gone-disk-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(root.join("test")).unwrap();
        let fd = open(&root, DIRECTORY, Mode::empty()).unwrap();
        let mut disk = Disk::listed(&root, &fd, ObjectFormat::Sha1, || 0).unwrap();
        let before = OPENS.get();
        for i in 0..50 {
            let name = format!("test/__snapshots__/{i}.snap");
            assert!(disk.stat(name.as_bytes()).unwrap().is_none());
        }
        assert_eq!(OPENS.get() - before, 2);
        // The next batch looks again.
        std::fs::create_dir(root.join("test/__snapshots__")).unwrap();
        std::fs::write(root.join("test/__snapshots__/7.snap"), "").unwrap();
        let mut next = Disk::listed(&root, &fd, ObjectFormat::Sha1, || 0).unwrap();
        assert!(next.stat(b"test/__snapshots__/7.snap").unwrap().is_some());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn stop_one_byte_past_observed_length_and_reject_both_size_races() {
        let format = ObjectFormat::Sha256;
        let mut growing = b"abcdef".as_slice();
        let error = hash_reader(&mut growing, 2, format).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
        assert_eq!(growing, b"def");
        let error = hash_reader(b"a".as_slice(), 2, format).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
        assert_eq!(
            hash_reader(io::empty(), 0, format).unwrap(),
            blob_hash(&[], format)
        );
        let bytes = [0x80; 65539];
        assert_eq!(
            hash_reader(bytes.as_slice(), bytes.len() as u64, format).unwrap(),
            blob_hash(&bytes, format)
        );
    }
}
