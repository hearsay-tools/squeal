//! What one folder gives git: the names in it, and its list of ignored files.
use crate::listing::inspect::{FLAGS, NOFOLLOW, Root};
use rustix::fs::{Dir, FileType, Mode, Stat, fstat, openat, statat};
use std::{
    hash::{BuildHasher, RandomState},
    path::Path,
};

/// The clock of the disk can be one tick behind, at most 10 ms.
const TICK: i128 = 50_000_000;

/// Whether a time on the disk is before `start`, for certain.
pub fn is_old((secs, nanos): (i64, i64), start: i128) -> bool {
    i128::from(secs) * 1_000_000_000 + i128::from(nanos) < start - TICK
}

/// Each change of a file or a folder moves `changed`, and another one in its
/// place has another number.
#[derive(Clone, Copy, PartialEq)]
pub struct Seen {
    disk: u64,
    inode: u64,
    changed: (i64, i64),
}
impl Seen {
    fn of(s: &Stat) -> Self {
        Self {
            disk: s.st_dev as _,
            inode: s.st_ino as _,
            changed: (s.st_ctime as _, s.st_ctime_nsec as _),
        }
    }
}

pub struct Folder {
    /// Before the names were read. None: so young that it may have changed
    /// after that and look the same.
    pub seen: Option<Seen>,
    pub names: u64,
    /// Its `.gitignore`, and whether that was old enough too.
    pub rules: Option<Seen>,
    rules_known: bool,
    pub below: Box<[Box<[u8]>]>,
}
impl Folder {
    pub fn is_known(&self) -> bool {
        self.seen.is_some() && self.rules_known
    }
}

pub fn look(root: &Root, path: &Path) -> Option<Seen> {
    let here = if path.as_os_str().is_empty() {
        Path::new(".")
    } else {
        path
    };
    let stat = statat(&root.fd, here, NOFOLLOW).ok()?;
    Some(Seen::of(&stat))
}

/// The names in one folder. `start`: if it changed after that, it has no `seen`.
/// None: it cannot be read, or is no plain part of this worktree.
pub fn read(root: &Root, hasher: &RandomState, path: &Path, start: i128) -> Option<Folder> {
    let top = path.as_os_str().is_empty();
    let here = if top { Path::new(".") } else { path };
    let dir = openat(&root.fd, here, FLAGS, Mode::empty()).ok()?;
    let stat = fstat(&dir).ok()?;
    // Another disk can have another clock.
    if stat.st_dev != fstat(&root.fd).ok()?.st_dev {
        return None;
    }
    let (mut names, mut below, mut rules) = (vec![], vec![], None);
    for item in Dir::read_from(&dir).ok()? {
        let item = item.ok()?;
        let name = item.file_name();
        let bytes = name.to_bytes();
        if matches!(bytes, b"." | b"..") {
            continue;
        }
        let kind = match item.file_type() {
            FileType::Unknown => {
                let stat = statat(&dir, name, NOFOLLOW).ok()?;
                FileType::from_raw_mode(stat.st_mode)
            }
            kind => kind,
        };
        if bytes == b".git" {
            if top {
                continue;
            }
            return None; // a repository of its own
        }
        if bytes == b".gitignore" {
            let stat = statat(&dir, name, NOFOLLOW).ok()?;
            if kind != FileType::RegularFile {
                return None;
            }
            rules = Some(Seen::of(&stat));
        }
        if kind == FileType::Directory {
            below.push(bytes.into());
        }
        names.push((bytes.to_vec(), kind.as_raw_mode()));
    }
    names.sort_unstable();
    let seen = Seen::of(&stat);
    Some(Folder {
        seen: is_old(seen.changed, start).then_some(seen),
        names: hasher.hash_one(&names),
        rules,
        rules_known: rules.is_none_or(|r| is_old(r.changed, start)),
        below: below.into(),
    })
}
