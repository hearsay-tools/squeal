//! What an installed package folder holds (032-611). Its files are read once.
//! Later looks only stat them: an install, and an edit of a file that pnpm
//! hard-linked, leave the times of the folder and the lockfile's bytes.
use super::root::{DIRECTORY, READ};
use super::{FileType, changed};
use rustix::fs::{AtFlags, Dir, Mode, Stat, openat, readlinkat, statat};
use rustix::io::Errno;
use squeal_keys::digest::sha256_text;
use squeal_keys::packages::FolderFiles;
use std::{
    collections::HashMap,
    ffi::OsStr,
    fmt::Write as _,
    fs::File,
    io::{self, Read as _},
    os::{fd::OwnedFd, unix::ffi::OsStrExt},
    sync::{Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

/// A change this shortly before a read can be followed by one with the same
/// file times.
const RACY_SECONDS: i64 = 2;
/// Digests of folders, by the stats of every file in them. The stats name the
/// inodes, so one table serves every worktree of the process.
static KNOWN: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
const MAX_KNOWN: usize = 1_024;

#[derive(Default)]
struct Walk {
    stats: String,
    newest: i64,
    /// Only a walk that reads fills it.
    files: Option<FolderFiles>,
    skip: Option<(u64, u64)>,
}

/// Without the directory `skip`: a linked folder can hold the worktree itself,
/// whose files are sources of their own.
pub(super) fn digest(
    parent: &OwnedFd,
    name: &OsStr,
    skip: Option<(u64, u64)>,
) -> io::Result<String> {
    let known = |stats: &str| {
        let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        known.as_ref()?.get(stats).cloned()
    };
    let mut look = Walk {
        skip,
        ..Walk::default()
    };
    look.directory(parent, name, "")?;
    if let Some(digest) = known(&sha256_text(&look.stats)) {
        return Ok(digest);
    }
    let began = SystemTime::now().duration_since(UNIX_EPOCH);
    let began = began.map_or(0, |at| at.as_secs() as i64);
    let mut read = Walk {
        files: Some(FolderFiles::default()),
        skip,
        ..Walk::default()
    };
    read.directory(parent, name, "")?;
    let digest = read.files.take().unwrap_or_default().digest();
    if read.newest + RACY_SECONDS < began {
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        let known = known.get_or_insert_default();
        if known.len() >= MAX_KNOWN {
            known.clear();
        }
        known.insert(sha256_text(&read.stats), digest.clone());
    }
    Ok(digest)
}

impl Walk {
    fn directory(&mut self, parent: &OwnedFd, name: &OsStr, at: &str) -> io::Result<()> {
        let fd = openat(parent, name, DIRECTORY, Mode::empty())?;
        let mut names = vec![];
        for entry in Dir::read_from(&fd)? {
            let name = OsStr::from_bytes(entry?.file_name().to_bytes()).to_owned();
            // Its packages are entries of the lockfile themselves. A folder
            // that is linked can be a repository (032-613).
            if !matches!(name.as_bytes(), b"." | b".." | b"node_modules" | b".git") {
                names.push(name);
            }
        }
        names.sort();
        for name in names {
            // Only for the digest.
            let shown = name.to_string_lossy();
            let path = if at.is_empty() {
                shown.into_owned()
            } else {
                format!("{at}/{shown}")
            };
            let stat = statat(&fd, &name, AtFlags::SYMLINK_NOFOLLOW)?;
            let kind = FileType::from_raw_mode(stat.st_mode);
            if kind == FileType::Directory {
                if self.skip == Some((stat.st_dev as u64, stat.st_ino as u64)) {
                    continue;
                }
                match self.directory(&fd, &name, &path) {
                    Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                        self.stat(&path, kind, &stat)?;
                        self.denied(path);
                    }
                    walked => walked?,
                }
                continue;
            }
            self.stat(&path, kind, &stat)?;
            let Some(files) = &mut self.files else {
                continue;
            };
            if kind == FileType::Symlink {
                let target = readlinkat(&fd, &name, vec![])?;
                files.link(path, target.to_string_lossy().into_owned());
            } else if kind == FileType::RegularFile {
                let file = match openat(&fd, &name, READ, Mode::empty()) {
                    Err(Errno::ACCESS) => {
                        self.denied(path);
                        continue;
                    }
                    file => File::from(file.map_err(|e| changed(e.into()))?),
                };
                let length = file.metadata()?.len();
                if files.file(path, file.take(length.saturating_add(1)))? != length {
                    return Err(io::ErrorKind::WouldBlock.into());
                }
            }
        }
        Ok(())
    }

    fn stat(&mut self, path: &str, kind: FileType, stat: &Stat) -> io::Result<()> {
        self.newest = self.newest.max(stat.st_ctime);
        writeln!(
            self.stats,
            "{path}\0{kind:?} {} {} {} {}.{} {}.{}",
            stat.st_dev,
            stat.st_ino,
            stat.st_size,
            stat.st_mtime,
            stat.st_mtime_nsec,
            stat.st_ctime,
            stat.st_ctime_nsec,
        )
        .map_err(io::Error::other)
    }

    fn denied(&mut self, path: String) {
        if let Some(files) = &mut self.files {
            files.denied(path);
        }
    }
}
