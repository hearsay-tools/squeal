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
    collections::{BTreeSet, HashMap},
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
/// More than the packages of a large workspace, which can all be linked folders:
/// every look asks for each. About 200 bytes for one.
const MAX_KNOWN: usize = 16_384;

/// What one look finds.
#[derive(Default)]
pub(super) struct Look {
    pub digest: String,
    /// The file that changed last.
    pub last: String,
    /// A line for each file, also for one that is not in the digest.
    pub files: String,
}

#[derive(Default)]
struct Walk<'a> {
    stats: String,
    /// Of a folder outside: files that the runs write themselves, which are in
    /// no digest, and their stats. It also leaves out each `*.log`, by its
    /// name: a program writes that, and no test is about it.
    own: Option<&'a BTreeSet<String>>,
    own_stats: String,
    newest: (i64, i64),
    /// The file that `newest` is of.
    last: String,
    /// Only a walk that reads fills it.
    files: Option<FolderFiles>,
}

pub(super) fn look(
    parent: &OwnedFd,
    name: &OsStr,
    own: Option<&BTreeSet<String>>,
) -> io::Result<Look> {
    let walk = |files| {
        let mut walk = Walk {
            own,
            files,
            ..Walk::default()
        };
        walk.directory(parent, name, "")?;
        let id = sha256_text(&format!("{own:?}{}", walk.stats));
        io::Result::Ok((id, walk))
    };
    let found = |digest, walk: Walk| Look {
        digest,
        last: walk.last,
        files: walk.own_stats + &walk.stats,
    };
    let (id, look) = walk(None)?;
    let known = || KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let digest = known().as_ref().and_then(|known| known.get(&id).cloned());
    if let Some(digest) = digest {
        return Ok(found(digest, look));
    }
    let began = SystemTime::now().duration_since(UNIX_EPOCH);
    let began = began.map_or(0, |at| at.as_secs() as i64);
    let (id, mut read) = walk(Some(FolderFiles::default()))?;
    let mut files = read.files.take().unwrap_or_default();
    for file in own.into_iter().flatten() {
        // Not as if it were not there.
        files.unread(file.clone(), "own");
    }
    let digest = files.digest();
    if read.newest.0 + RACY_SECONDS < began {
        let mut known = known();
        let known = known.get_or_insert_default();
        if known.len() >= MAX_KNOWN {
            known.clear();
        }
        known.insert(id, digest.clone());
    }
    Ok(found(digest, read))
}

impl Walk<'_> {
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
                match self.directory(&fd, &name, &path) {
                    Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                        self.stat(&path, kind, &stat)?;
                        self.denied(path);
                    }
                    walked => walked?,
                }
                continue;
            }
            if self.own.is_some() && kind == FileType::RegularFile && path.ends_with(".log") {
                continue;
            }
            let own = self.stat(&path, kind, &stat)?;
            let Some(files) = self.files.as_mut().filter(|_| !own) else {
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

    /// True for a file that the runs write themselves.
    fn stat(&mut self, path: &str, kind: FileType, stat: &Stat) -> io::Result<bool> {
        let own = self.own.is_some_and(|own| own.contains(path));
        // Unsigned on Linux, an i64 on macOS.
        #[allow(clippy::unnecessary_cast)]
        let changed = (stat.st_ctime, stat.st_ctime_nsec as i64);
        if !own && changed > self.newest {
            (self.newest, self.last) = (changed, path.to_owned());
        }
        writeln!(
            if own {
                &mut self.own_stats
            } else {
                &mut self.stats
            },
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
        Ok(own)
    }

    fn denied(&mut self, path: String) {
        if let Some(files) = &mut self.files {
            files.unread(path, "denied");
        }
    }
}
