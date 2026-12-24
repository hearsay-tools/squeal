//! What an installed package folder holds (032-611). Its files are read once.
//! Later looks only stat them: an install, and an edit of a file that pnpm
//! hard-linked, leave the times of the folder and the lockfile's bytes.
use super::root::DIRECTORY;
use super::{FileType, changed, read_file};
use rustix::fs::{AtFlags, Dir, Mode, openat, readlinkat, statat};
use squeal_keys::digest::sha256_text;
use squeal_keys::packages::FolderFiles;
use std::{
    collections::HashMap,
    ffi::OsStr,
    fmt::Write as _,
    io,
    os::fd::OwnedFd,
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
}

pub(super) fn digest(parent: &OwnedFd, name: &OsStr) -> io::Result<String> {
    let known = |stats: &str| {
        let known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        known.as_ref()?.get(stats).cloned()
    };
    let mut look = Walk::default();
    look.directory(parent, name, "")?;
    if let Some(digest) = known(&sha256_text(&look.stats)) {
        return Ok(digest);
    }
    let began = SystemTime::now().duration_since(UNIX_EPOCH);
    let began = began.map_or(0, |at| at.as_secs() as i64);
    let mut read = Walk {
        files: Some(FolderFiles::default()),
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
            let name = entry?.file_name().to_owned();
            let name = name
                .into_string()
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            // Its packages are entries of the lockfile themselves.
            if !matches!(&*name, "." | ".." | "node_modules") {
                names.push(name);
            }
        }
        names.sort();
        for name in names {
            let path = if at.is_empty() {
                name.clone()
            } else {
                format!("{at}/{name}")
            };
            let name = OsStr::new(&name);
            let stat = statat(&fd, name, AtFlags::SYMLINK_NOFOLLOW)?;
            let kind = FileType::from_raw_mode(stat.st_mode);
            if kind == FileType::Directory {
                self.directory(&fd, name, &path)?;
                continue;
            }
            self.newest = self.newest.max(stat.st_ctime as i64);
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
            .map_err(io::Error::other)?;
            let Some(files) = &mut self.files else {
                continue;
            };
            if kind == FileType::Symlink {
                let target = readlinkat(&fd, name, vec![])?.into_string();
                let target = target.map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                files.link(path, target);
            } else if let Some((bytes, _)) = read_file(&fd, name, stat).map_err(changed)? {
                files.file(path, &bytes);
            }
        }
        Ok(())
    }
}
