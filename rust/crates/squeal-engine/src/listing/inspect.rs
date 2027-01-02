//! No-follow directory descent, including on extra inputs that bypass ignores.
use super::{Scope, again, path, split::Threads};
use crate::{
    paths::PathId,
    quick::{Map, Set},
    revision::{FileStat, Ledger, down},
};
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags, Stat};
use rustix::io::Errno;
use squeal_watch::{Standing, Watch};
use std::{
    collections::{BTreeSet, HashSet, hash_map},
    ffi::{OsStr, OsString},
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
    /// A folder on the way, or in this place, that this user may not open or
    /// search: what is in there nobody here can tell (032-1321).
    Closed,
    Other,
}

pub(super) const FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::CLOEXEC)
    .union(OFlags::NOFOLLOW);
pub(super) const NOFOLLOW: AtFlags = AtFlags::SYMLINK_NOFOLLOW;

pub(super) struct Root {
    pub(super) fd: OwnedFd,
    before: Stat,
    /// Somebody writes into the folders all the time (032-762). Then a folder
    /// may move from the look at one file to the look at the next. Each file
    /// is still looked at without following a link, and what changed after its
    /// look is news for the next pass, as with a file that is written then.
    pub(super) moving: bool,
    /// The same of single folders (032-1394). Another folder in the place of one
    /// is still found.
    pub(super) restless: Vec<(PathBuf, Stat)>,
}
impl Root {
    pub fn open(path: &Path) -> io::Result<Self> {
        let fd = fs::open(path, FLAGS, Mode::empty())?;
        Ok(Self {
            before: fs::fstat(&fd)?,
            fd,
            moving: false,
            restless: vec![],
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

    /// Only local filesystems with fine-grained directory change times.
    pub(super) fn trusts_times(&self) -> bool {
        // ext, XFS, tmpfs. In particular no network or overlay mounts.
        #[cfg(target_os = "linux")]
        return fs::fstatfs(&self.fd)
            .is_ok_and(|s| matches!(s.f_type as u32, 0xEF53 | 0x5846_5342 | 0x0102_1994));
        #[cfg(not(target_os = "linux"))]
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

    /// An error if the folder is not as it was before.
    pub fn same(&self, before: &Stat, now: rustix::io::Result<Stat>) -> io::Result<()> {
        let is = |a: &Stat, b: &Stat| a.st_dev == b.st_dev && a.st_ino == b.st_ino;
        match &now {
            Ok(now) if is(before, now) && self.restless.iter().any(|(_, s)| is(s, now)) => Ok(()),
            _ => verify(before, now),
        }
    }

    /// Is this such a folder, or something in one?
    fn is_restless(&self, path: &Path) -> bool {
        self.restless.iter().any(|(dir, _)| path.starts_with(dir))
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

pub(super) fn leaf(dir: &OwnedFd, part: &OsStr, nested: bool) -> io::Result<Entry> {
    if part == ".git" {
        return Ok(Entry::Outside);
    }
    let stat = match fs::statat(dir, part, NOFOLLOW) {
        Ok(s) => s,
        Err(Errno::NOENT) => return Ok(Entry::Missing),
        Err(Errno::ACCESS) => return Ok(Entry::Closed),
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
pub(super) fn descend(dir: &OwnedFd, part: &OsStr, nested: bool) -> io::Result<Entry> {
    if part == ".git" {
        return Ok(Entry::Outside);
    }
    let next = match down(dir, part, FLAGS) {
        Ok(fd) => fd,
        Err(Errno::NOENT) => return Ok(Entry::Missing),
        Err(Errno::ACCESS) => return Ok(Entry::Closed),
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
    match is_repository(&next) {
        Ok(true) => Ok(Entry::Outside),
        Ok(false) => Ok(Entry::Directory(next)),
        // It may be listed but not searched.
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => Ok(Entry::Closed),
        Err(e) => Err(e),
    }
}

pub(super) fn is_repository(dir: &OwnedFd) -> io::Result<bool> {
    match fs::statat(dir, ".git", NOFOLLOW) {
        Ok(_) => Ok(true),
        Err(Errno::NOENT) => Ok(false),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn moved() -> io::Error {
    io::Error::new(
        io::ErrorKind::WouldBlock,
        "directory changed during inspection",
    )
}

pub(super) fn verify(a: &Stat, result: rustix::io::Result<Stat>) -> io::Result<()> {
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

/// The folders whose swap the watch tells until the look ends (032-1326).
pub(super) struct Told {
    all: Standing,
    guarded: HashSet<PathBuf>,
}
impl Told {
    /// None: open each folder before Git and compare it after.
    pub fn begin(root: &Root, watch: &mut Watch) -> Option<Self> {
        // A moving pass compares no folder with what it was.
        let all = if root.moving { None } else { watch.standing() }?;
        Some(Self {
            all,
            guarded: HashSet::new(),
        })
    }

    /// With each folder above it, as `guard` does.
    fn guards(&mut self, folder: &Path) -> bool {
        if !self.all.has(folder) {
            return false;
        }
        for path in folder.ancestors() {
            if path.as_os_str().is_empty() || self.guarded.contains(path) {
                break;
            }
            self.guarded.insert(path.to_owned());
        }
        true
    }

    pub fn verify(self, watch: &mut Watch) -> io::Result<()> {
        if watch.stood(&self.guarded) {
            Ok(())
        } else {
            Err(moved())
        }
    }
}

// Leave one slot for a directory leaf, even on a cache hit.
pub(super) const MAX_PARENTS: usize = 15;

#[derive(Default)]
pub(super) struct Walk {
    nested: bool,
    dirs: Map<OsString, (OwnedFd, Stat)>,
    closed: Map<OsString, Stat>,
    // Folders that were not there, until the walk rests. A missing file is
    // no proof here: the ledger asks the disk again.
    gone: Set<OsString>,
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
    ) -> io::Result<(Vec<u8>, BTreeSet<PathId>, Option<Told>)> {
        let mut told = Told::begin(root, watch);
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
                // against swaps during Git, saving the leaf stat for later. The
                // watch can tell of them too, without a visit.
                let parent = rel.parent().unwrap();
                if guarded != Some(parent.as_os_str()) {
                    // The watch tells of each name there.
                    let told = told.as_mut().filter(|_| !root.is_restless(parent));
                    if !told.is_some_and(|told| told.guards(parent)) {
                        self.guard(root, parent)?;
                    }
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
            if query && matches!(entry, Some(Entry::Outside | Entry::Closed)) {
                outside.insert(id);
            } else if query {
                // Prefix ./ to prevent leading colons from becoming pathspec magic.
                input.extend_from_slice(b"./");
                input.extend_from_slice(name);
                input.push(0);
            }
        }
        self.spill();
        Ok((input, outside, told))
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
                        root.same(before.get(), Ok(stat))?;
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
        if let Some((dir, _)) = self.dirs.get(parent.as_os_str()) {
            return leaf(dir, name, self.nested);
        }
        if let Some(boundary) = self.guard(root, parent)? {
            return Ok(boundary);
        }
        leaf(&self.dirs[parent.as_os_str()].0, name, self.nested)
    }

    // Keep ancestor swap detection across Git, without statting every leaf
    // before the wait. A boundary is not a directory to cache or walk into.
    fn guard(&mut self, root: &Root, parent: &Path) -> io::Result<Option<Entry>> {
        if parent.as_os_str().is_empty() || self.dirs.contains_key(parent.as_os_str()) {
            return Ok(None);
        }
        if self.gone.contains(parent.as_os_str()) {
            return Ok(Some(Entry::Missing));
        }
        let boundary = self.boundary(root, parent)?;
        if matches!(boundary, Some((Entry::Missing, _))) {
            self.gone.insert(parent.into());
        }
        Ok(boundary.map(|(entry, _)| entry))
    }

    /// First component the walk cannot enter. Retain the successful
    /// opens in this walk for the same final swap check as any leaf.
    pub(super) fn boundary(
        &mut self,
        root: &Root,
        parent: &Path,
    ) -> io::Result<Option<(Entry, PathBuf)>> {
        let mut prefix = PathBuf::new();
        for part in parent {
            prefix.push(part);
            if self.dirs.contains_key(prefix.as_os_str()) {
                continue;
            }
            // Bound even a single deep descent. Only the next open needs
            // its parent pinned; the other edges can be checked by name.
            let from = prefix.parent().unwrap();
            if self.dirs.len() == MAX_PARENTS {
                self.make_room(root, from);
            }
            let dir = if from.as_os_str().is_empty() {
                &root.fd
            } else {
                &self.dirs[from.as_os_str()].0
            };
            match descend(dir, part, self.nested)? {
                Entry::Directory(fd) => {
                    let stat = fs::fstat(&fd)?;
                    if let Some(before) = self.closed.remove(prefix.as_os_str())
                        && !root.moving
                    {
                        root.same(&before, Ok(stat))?;
                    }
                    self.dirs.insert(prefix.clone().into(), (fd, stat));
                }
                boundary => return Ok(Some((boundary, prefix))),
            }
        }
        Ok(None)
    }

    /// The way to `from` stays open too: the next names are often below it,
    /// and `verify` compares each folder on it (032-1306). Without that, or on
    /// a way that takes all the room, only `from` stays.
    fn make_room(&mut self, root: &Root, from: &Path) {
        let way = !root.moving && from.iter().count() < MAX_PARENTS;
        self.spill_except(|p| p == from || way && from.starts_with(p));
    }

    fn spill_except(&mut self, keep: impl Fn(&Path) -> bool) {
        for (path, (_, stat)) in self.dirs.extract_if(|p, _| !keep(Path::new(p))) {
            self.closed.insert(path, stat);
        }
    }

    pub fn spill(&mut self) {
        self.gone.clear();
        self.spill_except(|_| false);
    }

    /// Only a parent already opened in this pass on the worktree device.
    /// `verify` below reopens it from the root before any view can escape.
    pub(super) fn parent(&self, root: &Root, name: &Path) -> Option<&Stat> {
        self.closed
            .get(name.as_os_str())
            .filter(|s| s.st_dev == root.before.st_dev)
    }

    // Reopen every edge without following links and recheck markers too:
    // one could appear before the first fstat.
    pub fn verify(mut self, threads: Threads, root: &Root) -> io::Result<()> {
        if root.moving {
            return Ok(());
        }
        self.spill();
        let closed = self.closed.into_iter();
        let mut folders: Vec<_> = closed.map(|(p, s)| (PathBuf::from(p), s)).collect();
        folders.sort_unstable_by(|(a, _), (b, _)| a.cmp(b));
        let nested = self.nested;
        let parts = threads.each(&folders, |part| again::verify_all(root, nested, part));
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

    /// Sixty folders, four steps down, and the names in the order of git.
    fn wide(name: &str) -> (PathBuf, Vec<PathBuf>) {
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        let dir = tmp.join(format!("squeal-{name}-walk-{}", std::process::id()));
        let file = |i: usize| PathBuf::from(format!("a/b/c{}/d{i:02}/file", i / 20));
        let files: Vec<_> = (0..60).map(file).collect();
        for file in &files {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), "").unwrap();
        }
        // A folder that changes right after it was made could keep its times.
        std::thread::sleep(std::time::Duration::from_millis(20));
        (dir, files)
    }

    /// 032-1306: with fifteen of them open, all but one were closed, and the
    /// way to the next name was opened again.
    #[test]
    fn a_walk_in_order_opens_each_folder_once() {
        let (dir, files) = wide("once");
        let root = Root::open(&dir).unwrap();
        let mut walk = Walk::default();
        let before = OPENS.get();
        for file in &files {
            assert!(matches!(walk.inspect(&root, file), Ok(Entry::File(..))));
            assert!(walk.dirs.len() <= MAX_PARENTS);
        }
        // Sixty, and a, a/b and the three above them.
        assert_eq!(OPENS.get() - before, 65);
        walk.verify(Threads::new(1), &root).unwrap();
        // A way that is as long as there is room for.
        let deep: PathBuf = (0..40).map(|i| i.to_string()).collect();
        std::fs::create_dir_all(dir.join(&deep)).unwrap();
        let mut walk = Walk::default();
        for at in [&deep, &deep.join("x"), &files[0], &deep] {
            walk.inspect(&root, at).unwrap();
            assert!(walk.dirs.len() <= MAX_PARENTS);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The names after the change are asked in the folder that stayed open.
    #[test]
    fn a_way_that_is_swapped_during_the_walk_is_noticed_at_its_end() {
        for at in ["a", "a/b", "a/b/c1", "a/b/c1/d30"] {
            for what in ["moved away", "another one", "a repository"] {
                let (dir, files) = wide("swap");
                let (from, aside) = (dir.join(at), dir.join("aside"));
                let root = Root::open(&dir).unwrap();
                let mut walk = Walk::default();
                let seen = files.iter().enumerate().try_for_each(|(i, file)| {
                    if i == 31 && what == "a repository" {
                        std::fs::create_dir(from.join(".git")).unwrap();
                    } else if i == 31 {
                        std::fs::rename(&from, &aside).unwrap();
                    }
                    if i == 31 && what == "another one" {
                        std::fs::create_dir(&from).unwrap();
                        for entry in std::fs::read_dir(&aside).unwrap() {
                            let name = entry.unwrap().file_name();
                            std::fs::rename(aside.join(&name), from.join(&name)).unwrap();
                        }
                    }
                    walk.inspect(&root, file).map(drop)
                });
                let end = seen.and_then(|()| walk.verify(Threads::new(1), &root));
                let kind = end.map_err(|e| e.kind());
                assert_eq!(kind, Err(io::ErrorKind::WouldBlock), "{at}: {what}");
                std::fs::remove_dir_all(&dir).unwrap();
            }
        }
    }
}
