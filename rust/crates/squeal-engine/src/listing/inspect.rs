//! No-follow directory descent, including on extra inputs that bypass ignores.
use super::{Scope, path, split::Threads};
use crate::{
    paths::PathId,
    revision::{FileStat, Ledger, down},
};
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags, Stat};
use rustix::io::Errno;
use squeal_watch::Watch;
use std::{
    collections::{BTreeSet, HashMap, HashSet, hash_map},
    ffi::OsStr,
    io,
    os::fd::OwnedFd,
    path::{Path, PathBuf},
};

pub(super) enum Entry {
    Missing,
    Outside,
    File(FileStat, bool, bool),
    Link(FileStat),
    Directory(OwnedFd),
    Other,
}

pub(super) const FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::CLOEXEC)
    .union(OFlags::NOFOLLOW);
const NOFOLLOW: AtFlags = AtFlags::SYMLINK_NOFOLLOW;

pub(super) struct Root {
    pub(super) fd: OwnedFd,
    before: Stat,
    /// Somebody writes into the folders all the time (032-762). Then a folder
    /// may move from the look at one file to the look at the next. Each file
    /// is still looked at without following a link, and what changed after its
    /// look is news for the next pass, as with a file that is written then.
    pub(super) moving: bool,
}
impl Root {
    pub fn open(path: &Path) -> io::Result<Self> {
        let fd = fs::open(path, FLAGS, Mode::empty())?;
        Ok(Self {
            before: fs::fstat(&fd)?,
            fd,
            moving: false,
        })
    }

    /// Is this name `.git`, and a folder there? The names in such a folder stay
    /// outside. That it stands there is something for a test that looked for a
    /// repository and found none (032-787). A link above it counts as keying
    /// follows it: `Index::stands` compares the two.
    pub fn repository(&self, path: &Path) -> io::Result<bool> {
        if path.file_name() != Some(OsStr::new(".git")) {
            return Ok(false);
        }
        match fs::statat(&self.fd, path, NOFOLLOW) {
            Ok(s) => Ok(FileType::from_raw_mode(s.st_mode) == FileType::Directory),
            Err(Errno::NOENT | Errno::NOTDIR | Errno::LOOP) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    /// Only local filesystems with fine-grained directory change times. A
    /// moving pass skips final verification, so its early stats prove nothing.
    pub(super) fn trusts_times(&self) -> bool {
        #[cfg(target_os = "linux")]
        if !self.moving {
            // ext, XFS, tmpfs. In particular no network or overlay mounts.
            return fs::fstatfs(&self.fd)
                .is_ok_and(|s| matches!(s.f_type as u32, 0xEF53 | 0x5846_5342 | 0x0102_1994));
        }
        false
    }

    // Directory views deliberately re-resolve descendants for the second read.
    pub fn inspect(&self, path: &Path) -> io::Result<Entry> {
        self.resolve(path, false, leaf)
    }
    /// Also what is in a nested repository. For a folder that a test named.
    pub fn inspect_nested(&self, path: &Path) -> io::Result<Entry> {
        self.resolve(path, true, leaf)
    }

    fn resolve(
        &self,
        path: &Path,
        nested: bool,
        last: fn(&OwnedFd, &OsStr, bool) -> io::Result<Entry>,
    ) -> io::Result<Entry> {
        let mut child = None;
        let mut parts = path.iter().peekable();
        while let Some(part) = parts.next() {
            let dir = child.as_ref().unwrap_or(&self.fd);
            if parts.peek().is_none() {
                return last(dir, part, nested);
            }
            match descend(dir, part, nested)? {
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
        let now = fs::statat(fs::CWD, path, NOFOLLOW);
        match &now {
            Ok(b) if self.moving && self.before.st_dev == b.st_dev => {
                if self.before.st_ino == b.st_ino {
                    Ok(())
                } else {
                    Err(moved())
                }
            }
            _ => verify(&self.before, now),
        }
    }
}

fn leaf(dir: &OwnedFd, part: &OsStr, nested: bool) -> io::Result<Entry> {
    if part == ".git" {
        return Ok(Entry::Outside);
    }
    let stat = match fs::statat(dir, part, NOFOLLOW) {
        Ok(s) => s,
        Err(Errno::NOENT) => return Ok(Entry::Missing),
        Err(e) => return Err(e.into()),
    };
    Ok(match FileType::from_raw_mode(stat.st_mode) {
        FileType::Directory => match descend(dir, part, nested)? {
            Entry::Missing => return Err(moved()),
            entry => entry,
        },
        FileType::Symlink => Entry::Link(FileStat::from_disk(&stat)?),
        FileType::RegularFile => Entry::File(
            FileStat::from_disk(&stat)?,
            stat.st_nlink > 1,
            stat.st_mode & 0o111 != 0,
        ),
        _ => Entry::Other,
    })
}

/// `nested`: go on into a folder with a repository of its own.
fn descend(dir: &OwnedFd, part: &OsStr, nested: bool) -> io::Result<Entry> {
    if part == ".git" {
        return Ok(Entry::Outside);
    }
    let next = match down(dir, part, FLAGS) {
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
    if nested {
        return Ok(Entry::Directory(next));
    }
    match fs::statat(&next, ".git", NOFOLLOW) {
        Ok(_) => Ok(Entry::Outside),
        Err(Errno::NOENT) => Ok(Entry::Directory(next)),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn moved() -> io::Error {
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

// Leave one slot for a directory leaf, even on a cache hit.
const MAX_PARENTS: usize = 15;

#[derive(Default)]
pub(super) struct Walk {
    nested: bool,
    dirs: HashMap<PathBuf, (OwnedFd, Stat)>,
    closed: HashMap<PathBuf, Stat>,
    // Folders that were not there, until the walk rests. A missing file is
    // no proof here: the ledger asks the disk again.
    gone: HashSet<PathBuf>,
    // Last such prefix, with its slash. Names from one test often come together.
    recent: Vec<u8>,
}
impl Walk {
    /// For exact inputs only. It names each file it is asked for, so nothing
    /// else of a nested repository gets in (032-767).
    pub fn into_nested() -> Self {
        Self {
            nested: true,
            ..Self::default()
        }
    }

    // Decide holds exactly once, in PathId order. Git rejects paths beyond
    // symlinks, so check scope before submitting names. Keep no leaf evidence.
    pub fn ignore_input(
        &mut self,
        root: &Root,
        ledger: &Ledger,
        selection: &[(PathId, Scope)],
        watch: &mut Watch,
        now: u64,
        held: &mut BTreeSet<PathId>,
    ) -> io::Result<(Vec<u8>, BTreeSet<PathId>)> {
        let mut input = Vec::new();
        let mut outside = BTreeSet::new();
        let mut guarded = None;
        for &(id, scope) in selection {
            let name = ledger.paths().require(id)?;
            let rel = path(name);
            let query = scope == Scope::CheckIgnore;
            let tracked = ledger.record(id).is_some();
            let entry = if query || !tracked {
                Some(self.inspect(root, rel)?)
            } else {
                // Tracked files cannot be held. Guard only their parents
                // against swaps during Git, saving the leaf stat for later.
                let parent = rel.parent().unwrap();
                if guarded != Some(parent.as_os_str()) {
                    self.guard(root, parent)?;
                    guarded = Some(parent.as_os_str());
                }
                None
            };
            let exists = matches!(entry, Some(Entry::File(..) | Entry::Link(_)));
            if watch.hold_temp(now, rel, exists, tracked) {
                held.insert(id);
                continue;
            }
            held.remove(&id);
            if query && matches!(entry, Some(Entry::Outside)) {
                outside.insert(id);
            } else if query {
                // Prefix ./ to prevent leading colons from becoming pathspec magic.
                input.extend_from_slice(b"./");
                input.extend_from_slice(name);
                input.push(0);
            }
        }
        self.spill();
        Ok((input, outside))
    }

    /// What `inspect` says of all these, on several threads. None: ask again
    /// there. That is for a folder, which would stay open. Each thread has a
    /// walk of its own, and this one takes over its folders: two that found
    /// another folder at one name do not agree, as when one walk opens it again.
    pub fn inspect_all(
        &mut self,
        threads: Threads,
        root: &Root,
        ledger: &Ledger,
        selection: &[(PathId, Scope)],
    ) -> io::Result<Vec<Option<Entry>>> {
        let nested = self.nested;
        let parts = threads.each(selection, |part| {
            let mut walk = Walk {
                nested,
                ..Self::default()
            };
            let mut found = Vec::with_capacity(part.len());
            for &(id, _) in part {
                let entry = walk.inspect(root, path(ledger.paths().require(id)?))?;
                found.push((!matches!(entry, Entry::Directory(_))).then_some(entry));
            }
            walk.spill();
            Ok((found, walk.closed))
        });
        let parts = parts.into_iter().collect::<io::Result<Vec<_>>>()?;
        let mut all = Vec::with_capacity(selection.len());
        for (found, folders) in parts {
            all.extend(found);
            for (path, stat) in folders {
                match self.closed.entry(path) {
                    hash_map::Entry::Vacant(slot) => _ = slot.insert(stat),
                    hash_map::Entry::Occupied(before) if !root.moving => {
                        verify(before.get(), Ok(stat))?;
                    }
                    hash_map::Entry::Occupied(_) => (),
                }
            }
        }
        Ok(all)
    }

    pub fn inspect(&mut self, root: &Root, path: &Path) -> io::Result<Entry> {
        self.inspect_at(root, path)
            .map_err(|e| io::Error::new(e.kind(), format!("inspect {path:?}: {e}")))
    }

    fn inspect_at(&mut self, root: &Root, path: &Path) -> io::Result<Entry> {
        let parent = path.parent().unwrap();
        let name = path.file_name().unwrap();
        if parent.as_os_str().is_empty() {
            return leaf(&root.fd, name, self.nested);
        }
        if let Some((dir, _)) = self.dirs.get(parent) {
            return leaf(dir, name, self.nested);
        }
        if let Some(boundary) = self.guard(root, parent)? {
            return Ok(boundary);
        }
        leaf(&self.dirs[parent].0, name, self.nested)
    }

    /// Only a missing parent proves all its descendants absent. Keep the
    /// successful opens for the final swap check, as on any other walk.
    pub fn below_missing(&mut self, root: &Root, name: &Path) -> io::Result<bool> {
        if !self.recent.is_empty()
            && name
                .as_os_str()
                .as_encoded_bytes()
                .starts_with(&self.recent)
        {
            return Ok(true);
        }
        Ok(matches!(
            self.guard(root, name.parent().unwrap())?,
            Some(Entry::Missing)
        ))
    }

    pub fn take_missing(&mut self) -> HashSet<PathBuf> {
        let missing = std::mem::take(&mut self.gone);
        self.spill();
        missing
    }

    /// A second independent look, after Git, instead of a ledger stat of
    /// each name below. Even a link or a new boundary calls for a retry.
    pub fn confirm_missing(&mut self, root: &Root, missing: HashSet<PathBuf>) -> io::Result<()> {
        for dir in missing {
            if !matches!(self.guard(root, &dir)?, Some(Entry::Missing)) {
                return Err(moved());
            }
        }
        self.spill();
        Ok(())
    }

    // Keep ancestor swap detection across Git, without statting every leaf
    // before the wait. A boundary is not a directory to cache or walk into.
    fn guard(&mut self, root: &Root, parent: &Path) -> io::Result<Option<Entry>> {
        if parent.as_os_str().is_empty() || self.dirs.contains_key(parent) {
            return Ok(None);
        }
        let mut prefix = PathBuf::new();
        for part in parent {
            prefix.push(part);
            if self.dirs.contains_key(&prefix) {
                continue;
            }
            if self.gone.contains(&prefix) {
                return Ok(Some(Entry::Missing));
            }
            // Bound even a single deep descent. Only the next open needs
            // its parent pinned; the other edges can be checked by name.
            let from = prefix.parent().unwrap();
            if self.dirs.len() == MAX_PARENTS {
                self.spill_except(Some(from));
            }
            let dir = if from.as_os_str().is_empty() {
                &root.fd
            } else {
                &self.dirs[from].0
            };
            match descend(dir, part, self.nested)? {
                Entry::Directory(fd) => {
                    let stat = fs::fstat(&fd)?;
                    if let Some(before) = self.closed.remove(&prefix)
                        && !root.moving
                    {
                        verify(&before, Ok(stat))?;
                    }
                    self.dirs.insert(prefix.clone(), (fd, stat));
                }
                boundary => {
                    if matches!(boundary, Entry::Missing) {
                        self.recent.clear();
                        self.recent
                            .extend_from_slice(prefix.as_os_str().as_encoded_bytes());
                        self.recent.push(b'/');
                        self.gone.insert(prefix);
                    }
                    return Ok(Some(boundary));
                }
            }
        }
        Ok(None)
    }

    fn spill_except(&mut self, keep: Option<&Path>) {
        for (path, (_, stat)) in self.dirs.extract_if(|p, _| Some(p.as_path()) != keep) {
            self.closed.insert(path, stat);
        }
    }

    pub fn spill(&mut self) {
        self.gone.clear();
        self.recent.clear();
        self.spill_except(None);
    }

    /// Only a parent already opened in this pass on the worktree device.
    /// `verify` below reopens it from the root before any view can escape.
    pub(super) fn parent(&self, root: &Root, name: &Path) -> Option<&Stat> {
        self.closed
            .get(name)
            .filter(|s| s.st_dev == root.before.st_dev)
    }

    // Reopen every edge without following links and recheck markers too:
    // one could appear before the first fstat.
    pub fn verify(mut self, threads: Threads, root: &Root) -> io::Result<()> {
        if root.moving {
            return Ok(());
        }
        self.spill();
        let nested = self.nested;
        let folders: Vec<_> = self.closed.into_iter().collect();
        let parts = threads.each(&folders, |part| {
            part.iter().try_for_each(|(path, before)| {
                let Entry::Directory(fd) = root.resolve(path, nested, descend)? else {
                    return Err(moved());
                };
                verify(before, fs::fstat(fd))
            })
        });
        parts.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::revision::OPENS;

    /// 032-686: 2,000 test files ask for a snapshot in one folder that is not there.
    #[test]
    fn a_missing_folder_is_opened_once_until_the_walk_rests() {
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        let dir = tmp.join(format!("squeal-gone-walk-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        std::fs::create_dir(dir.join("test")).unwrap();
        let root = Root::open(&dir).unwrap();
        let mut walk = Walk::default();
        let snap = |i: usize| PathBuf::from(format!("test/__snapshots__/{i}.snap"));
        let before = OPENS.get();
        for i in 0..50 {
            let entry = walk.inspect(&root, &snap(i)).unwrap();
            assert!(matches!(entry, Entry::Missing));
        }
        assert_eq!(OPENS.get() - before, 2);
        // Git runs while the walk rests: what comes after it is a new look.
        walk.spill();
        std::fs::create_dir(dir.join("test/__snapshots__")).unwrap();
        std::fs::write(dir.join(snap(7)), "").unwrap();
        // The file, or that its parent moved if the clock has ticked since.
        let entry = walk.inspect(&root, &snap(7));
        assert!(!matches!(entry, Ok(Entry::Missing)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
