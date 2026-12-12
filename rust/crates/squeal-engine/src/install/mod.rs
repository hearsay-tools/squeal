//! A fresh disk observation for one project's install and its lazy scans.
mod root;

use root::{DIRECTORY, READ, Root};
use rustix::fs::{AtFlags, Dir, FileType, Mode, Stat, openat, readlinkat, statat};
use squeal_keys::{
    js::stat_ms,
    packages::{EntryKind, InstallSource},
};
use std::{
    cell::OnceCell,
    ffi::OsStr,
    fs::File,
    io::{self, Read},
    os::fd::OwnedFd,
    path::Path,
};

/// Construct once per observation. Check [`Self::finish`] after the last
/// dependency segment: compatibility readers can turn I/O errors into bytes.
pub struct DiskInstall {
    root: Root,
    failure: OnceCell<io::Error>,
}

impl DiskInstall {
    pub fn new(root: &Path) -> io::Result<Self> {
        Ok(Self {
            root: Root::new(root)?,
            failure: OnceCell::new(),
        })
    }

    /// Consuming the source requires dropping all lazy graphs first.
    /// A retry must start a new observation, never clear this failure.
    pub fn finish(self) -> io::Result<()> {
        self.failure.into_inner().map_or(Ok(()), Err)
    }

    fn observe<T>(&self, op: &str, path: &str, result: io::Result<T>) -> io::Result<T> {
        result.map_err(|e| {
            let message = format!("install {op} {path}: {e}");
            self.failure
                .get_or_init(|| io::Error::new(e.kind(), message.clone()));
            io::Error::new(e.kind(), message)
        })
    }
}

fn optional<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(None)
        }
        other => other.map(Some),
    }
}

impl InstallSource for DiskInstall {
    fn read(&self, path: &str) -> io::Result<Option<Vec<u8>>> {
        self.observe("read", path, optional(self.root.at(path, true, read_file)))
            .map(Option::flatten)
    }

    fn entries(&self, path: &str) -> io::Result<Vec<(String, EntryKind)>> {
        let result = self.root.at(path, true, list);
        // Unlike an empty directory, absence tells lazy package scans to
        // choose the opaque fallback. It is normal for optional scopes.
        match result {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                Err(e)
            }
            result => self.observe("list", path, result),
        }
    }

    fn patch_directory_id(&self, path: &str) -> io::Result<Option<String>> {
        let result = self.root.at(path, true, |_, _, s| {
            Ok((FileType::from_raw_mode(s.st_mode) == FileType::Directory)
                .then(|| format!("{}:{}", s.st_dev, s.st_ino)))
        });
        self.observe("patch directory", path, optional(result))
            .map(Option::flatten)
    }

    fn modified(&self, path: &str) -> io::Result<Option<f64>> {
        let result = self.root.at(path, false, |_, _, s| {
            fn nanos(n: impl TryInto<i64>) -> io::Result<i64> {
                n.try_into()
                    .map_err(|_| io::Error::other("invalid stat nanoseconds"))
            }
            Ok(stat_ms(s.st_mtime, nanos(s.st_mtime_nsec)?))
        });
        self.observe("lstat", path, optional(result))
    }

    fn read_link(&self, path: &str) -> io::Result<String> {
        let result = self.root.at(path, false, |dir, name, _| {
            let target = readlinkat(dir, name, Vec::new())?;
            target
                .into_string()
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
        });
        self.observe("readlink", path, result)
    }
}

fn list(parent: &OwnedFd, name: &OsStr, _: Stat) -> io::Result<Vec<(String, EntryKind)>> {
    let fd = openat(parent, name, DIRECTORY, Mode::empty())?;
    let mut entries = Vec::new();
    for item in Dir::read_from(&fd)? {
        let item = item?;
        let name = item
            .file_name()
            .to_str()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if matches!(name, "." | "..") {
            continue;
        }
        let mut kind = item.file_type();
        if kind == FileType::Unknown {
            kind = FileType::from_raw_mode(statat(&fd, name, AtFlags::SYMLINK_NOFOLLOW)?.st_mode);
        }
        let kind = match kind {
            FileType::Directory => EntryKind::Directory,
            FileType::RegularFile => EntryKind::File,
            FileType::Symlink => EntryKind::Link,
            _ => EntryKind::Other,
        };
        entries.push((name.to_owned(), kind));
    }
    Ok(entries)
}

fn read_file(dir: &OwnedFd, name: &OsStr, stat: Stat) -> io::Result<Option<Vec<u8>>> {
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Ok(None);
    }
    let file = File::from(openat(dir, name, READ, Mode::empty())?);
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let mut bytes = vec![];
    file.take(
        meta.len()
            .checked_add(1)
            .ok_or(io::ErrorKind::FileTooLarge)?,
    )
    .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != meta.len() {
        return Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "size changed while reading",
        ));
    }
    Ok(Some(bytes))
}
