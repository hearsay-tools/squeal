//! What stood in the worktree when a run was sent, read from the disk.
use super::super::{git, views::bare};
use super::*;
use crate::quick::{Map, Set};
use rustix::fs::{self, Dir, FileType, Mode};
use squeal_watch::Watch;
use std::{
    collections::BTreeSet,
    ffi::OsString,
    sync::{Arc, OnceLock},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Git's names in the last pass. They never prove absence: git is silent about
/// an empty directory, a pipe or a socket.
pub(crate) struct Names {
    /// Tracked and untracked, also a tracked file that is deleted.
    pub members: Arc<git::Membership>,
    /// What git did not look into: ignored entries and nested checkouts.
    pub opaque: BTreeSet<PathBuf>,
    /// The checkouts among `opaque` that git does not ignore.
    pub nested: BTreeSet<PathBuf>,
}

impl Names {
    /// Did git ignore this name in the last pass? It says nothing of one that
    /// was gone by then, unless its folder is ignored.
    pub fn ignores(&self, name: &str) -> bool {
        let mut above = Path::new(name).ancestors();
        above.any(|dir| self.opaque.contains(dir) && !self.nested.contains(dir))
    }
}

/// A directory read to its end, with its entries, NUL-terminated.
pub(super) struct Folder {
    pub rel: PathBuf,
    pub names: Vec<u8>,
    pub stamp: Option<Stamp>,
    /// Of the watch, before the entries were read. What came later is after it.
    /// None if not all the names are plain ASCII.
    pub mark: Option<u64>,
}

/// What stood in the worktree when a run was launched.
pub(crate) struct Launch {
    pub(crate) root: PathBuf,
    pub(in crate::listing) names: Arc<Names>,
    /// Each directory that was read to its end. Any other one proves nothing
    /// about what is in it.
    pub(super) read: Vec<Folder>,
    /// More folders that stood then (`stand`).
    stood: HashSet<PathBuf>,
    /// Names an overlapping run says it wrote.
    shared: BTreeSet<PathBuf>,
    /// The same of two runs that are both on another machine (032-1308).
    beside: BTreeSet<PathBuf>,
    pub(crate) git: Option<Git>,
    /// See `Launch::watched`.
    pub(super) never: HashSet<String>,
    /// Flat listings from the selected revision still held through every pass.
    views: HashMap<PathId, String>,
    /// Before the first look at the disk.
    began: Duration,
    /// When it began, for a run on a remote machine (`Listing::launch_there`).
    pub(in crate::listing) there: Option<Duration>,
    /// Both questions after a run ask it. Kept only between them (`judged`).
    folded: OnceLock<Folded>,
}

/// Bounds of one launch: entries in all, and depth. What is beyond them stays unread, so
/// nothing in it is scratch.
pub(super) const TOTAL: usize = 200_000;
/// So many one directory may have. If git does not ignore it, it may have half of what
/// is left, so a huge one leaves enough to the others (032-1423).
pub(super) const ENTRIES: usize = 4096;
const DEPTH: usize = 64;
/// So many names `Launch::stand` looks at.
const FOLDERS: usize = 1024;

/// Two spellings of one file on a caseless disk must not look like two files.
pub(super) fn fold(path: &Path) -> PathBuf {
    path.to_string_lossy().to_lowercase().into()
}

fn clock() -> Option<Duration> {
    SystemTime::now().duration_since(UNIX_EPOCH).ok()
}

struct Walk<'a> {
    opaque: &'a BTreeSet<PathBuf>,
    left: usize,
    read: Vec<Folder>,
    watch: Option<&'a mut Watch>,
}

impl Walk<'_> {
    /// Descend by open parent, never by name, so no link can redirect it.
    fn read(&mut self, rel: PathBuf, dir: OwnedFd, depth: usize) -> io::Result<()> {
        let opaque = self.opaque.contains(&rel);
        // The watch leaves these out, but tests make their projects there.
        let mark = self.watch.as_mut().map(|watch| {
            if opaque {
                watch.note(&rel, &dir);
            }
            watch.mark()
        });
        let stamp = Stamp::settled(&dir);
        let mut dir = Dir::new(dir)?;
        let mut names = vec![];
        let mut below = vec![];
        let most = if opaque { 0 } else { self.left / 2 };
        let least = self.left.saturating_sub(most.max(ENTRIES));
        for item in dir.by_ref() {
            let item = item?;
            let name = item.file_name().to_bytes();
            match name {
                b"." | b".." => continue,
                b".git" if depth == 0 => continue,
                // A nested checkout is a boundary, as in every listing.
                b".git" => return Ok(()),
                _ => (),
            }
            if self.left == least {
                return Ok(());
            }
            self.left -= 1;
            names.extend_from_slice(item.file_name().to_bytes_with_nul());
            // No recorder reports a path below node_modules.
            if matches!(item.file_type(), FileType::Directory | FileType::Unknown)
                && name != b"node_modules"
            {
                below.push(path(name).to_owned());
            }
        }
        // An ignored directory can hold a whole build. Its entries are enough.
        if depth < DEPTH && !opaque {
            for name in below {
                // One that cannot be opened or read stays unread, no more.
                if let Ok(fd) = fs::openat(
                    dir.fd()?,
                    &name,
                    super::super::inspect::FLAGS,
                    Mode::empty(),
                ) {
                    let _ = self.read(rel.join(name), fd, depth + 1);
                }
            }
        }
        // A disk can find such a name by a plain one (`squeal_watch`'s came.rs), and
        // no event tells that it stood here.
        let mark = mark.filter(|_| names.is_ascii());
        self.read.push(Folder {
            rel,
            names,
            stamp,
            mark,
        });
        Ok(())
    }
}

impl Launch {
    /// The folders that were read to their end and had settled.
    pub(in crate::listing) fn stamps(&self) -> HashMap<&Path, Stamp> {
        let read = self.read.iter();
        read.filter_map(|f| Some((f.rel.as_path(), f.stamp?)))
            .collect()
    }

    /// A later pass may restore the digest, but not the proof.
    pub(crate) fn moved(&mut self, ledger: &Ledger, moved: &[String]) {
        for name in moved {
            if let Some(dir) = name.strip_suffix('/')
                && let Some(id) = ledger.paths().lookup(dir.as_bytes())
            {
                self.views.remove(&id);
            }
        }
    }

    /// Look which of `inputs` are folders, where `read` does not go: below a folder
    /// that git ignores (032-1324). The key has such a name as absent.
    pub(crate) fn stand(&mut self, ledger: &Ledger, inputs: impl Iterator<Item = PathId>) {
        let Ok(root) = Root::open(&self.root) else {
            return;
        };
        let absent = inputs.filter(|&id| ledger.hash(id) == Content::Absent);
        let names = absent.filter_map(|id| str::from_utf8(ledger.paths().resolve(id)?).ok());
        for name in names.filter(|name| self.names.ignores(name)).take(FOLDERS) {
            let rel = Path::new(name);
            if matches!(root.inspect(rel), Ok(Entry::Directory(_))) {
                self.stood.insert(fold(rel));
            }
        }
    }

    /// What the run made is known. The names are most of what this holds.
    pub(crate) fn judged(&mut self) {
        self.folded.take();
    }

    pub(crate) fn held(&self, dir: PathId, digest: &str) -> bool {
        self.views.get(&dir).is_some_and(|h| h == digest)
    }

    /// Did another run on another machine write in this folder meanwhile? It can
    /// have been the same machine, and the same tree on it.
    pub(super) fn used_there(&self, dir: &Path) -> bool {
        let dir = fold(dir);
        let next = self.beside.range(dir.clone()..).next();
        next.is_some_and(|p| p.starts_with(&dir))
    }

    #[cfg(test)]
    pub fn elsewhere(&self) -> bool {
        self.there.is_some()
    }

    /// The run overlapped another that says it wrote `scratch`. What that one
    /// wrote on another machine's disk takes nothing from this one (032-1220).
    pub fn share(&mut self, scratch: &Scratch) {
        if scratch.there {
            if self.there.is_some() {
                self.beside.extend(scratch.wrote.iter().cloned());
            }
            return;
        }
        let own = scratch.files.values().flatten();
        let names = own.filter(|(_, own)| !own.missed);
        self.shared.extend(names.map(|(p, _)| fold(Path::new(p))));
    }
}

/// The names of `Launch` that stay as they are after the run was sent, folded.
struct Folded {
    read: Map<OsString, Set<OsString>>,
    members: Set<OsString>,
    above: Set<OsString>,
    opaque: BTreeSet<PathBuf>,
}

impl Folded {
    fn new(ledger: &Ledger, launch: &Launch) -> io::Result<Self> {
        let mut read = Map::default();
        let mut twice = vec![];
        for folder in &launch.read {
            let dir = fold(&folder.rel);
            let mut names = Set::default();
            for name in folder.names.split_inclusive(|&b| b == 0) {
                let name = fold(path(&name[..name.len() - 1])).into_os_string();
                // Two directories under one folded name: neither speaks for both.
                if names.contains(&name) {
                    twice.push(dir.join(&name));
                }
                names.insert(name);
            }
            read.insert(dir.into_os_string(), names);
        }
        for dir in twice {
            read.remove(dir.as_os_str());
        }
        let mut members = Set::default();
        let mut above = Set::default();
        for &id in &launch.names.members.ids {
            let name = fold(path(ledger.paths().require(id)?));
            for dir in name.ancestors().skip(1) {
                // A known directory was added with every directory above it.
                if !above.insert(dir.as_os_str().to_owned()) {
                    break;
                }
            }
            members.insert(name.into_os_string());
        }
        Ok(Self {
            read,
            members,
            above,
            opaque: launch.names.opaque.iter().map(|p| fold(p)).collect(),
        })
    }
}

/// `Launch` with folded names, built only for a run with scratch.
pub(super) struct Stood<'a> {
    shared: &'a BTreeSet<PathBuf>,
    stood: &'a HashSet<PathBuf>,
    began: Duration,
    names: &'a Folded,
}

impl<'a> Stood<'a> {
    pub fn new(ledger: &Ledger, launch: &'a Launch) -> io::Result<Self> {
        let names = match launch.folded.get() {
            Some(names) => names,
            None => {
                let names = Folded::new(ledger, launch)?;
                launch.folded.get_or_init(|| names)
            }
        };
        Ok(Self {
            shared: &launch.shared,
            stood: &launch.stood,
            began: launch.began,
            names,
        })
    }

    /// Did a folder stand here that is no part of git's own names?
    pub fn folder(&self, name: &Path) -> bool {
        let rel = fold(name);
        (self.names.read.contains_key(rel.as_os_str()) || self.stood.contains(&rel))
            && !self.names.members.contains(rel.as_os_str())
    }

    /// Git's own, or another run's. A deleted tracked file is absent, but git
    /// still tracks it.
    pub(super) fn claimed(&self, rel: &PathBuf) -> bool {
        let shared = self.shared.range(rel.clone()..).next();
        let mut above = rel.ancestors();
        self.names.above.contains(rel.as_os_str())
            || above.any(|p| self.names.members.contains(p.as_os_str()) || self.shared.contains(p))
            || shared.is_some_and(|p| p.starts_with(rel))
    }

    /// Was each part of this folder there at launch? Only the names that the launch read
    /// say so, or a folder whose names have not changed since (032-1424).
    pub(super) fn proved(&self, root: &Root, folder: &Path) -> bool {
        let mut dir = PathBuf::new();
        for part in folder {
            let known = self.names.read.get(fold(&dir).as_os_str());
            let stood = match (known, root.inspect(&dir)) {
                (Some(names), _) => names.contains(fold(Path::new(part)).as_os_str()),
                (None, Ok(Entry::Directory(fd))) => {
                    Stamp::of(&fd).is_ok_and(|stamp| stamp.proof(self.began).is_some())
                }
                _ => false,
            };
            dir.push(part);
            if !stood || !matches!(root.inspect(&dir), Ok(Entry::Directory(_))) {
                return false;
            }
        }
        true
    }

    /// The topmost part of this name that nothing has now, for a run elsewhere
    /// that began at `at`. The lane proves that the machine lacks the name, and
    /// what comes here from now on is found when the run is judged. A part above
    /// it must be a folder that was there at the launch: git named it, or the
    /// names beside it are older.
    pub fn missing_there(&self, root: &Root, name: &Path, at: Duration) -> Option<PathBuf> {
        if cfg!(target_os = "macos") && !name.as_os_str().is_ascii() || self.claimed(&fold(name)) {
            return None;
        }
        let mut dir = PathBuf::new();
        for part in name {
            let next = dir.join(part);
            let rel = fold(&next);
            match root.inspect(&next).ok()? {
                // What git ignored there has gone meanwhile.
                Entry::Missing if self.names.opaque.iter().any(|p| p.starts_with(&rel)) => {
                    return None;
                }
                Entry::Missing => {
                    return (!self.names.above.contains(rel.as_os_str())).then_some(next);
                }
                Entry::Directory(_)
                    if self.names.above.contains(rel.as_os_str())
                        || self.names.opaque.contains(&rel) => {}
                Entry::Directory(_) => {
                    let Entry::Directory(beside) = root.inspect(&dir).ok()? else {
                        return None;
                    };
                    Stamp::of(&beside).ok()?.proof(at)?;
                }
                _ => return None,
            }
            dir = next;
        }
        None
    }

    /// The topmost part of this name that nothing had at launch. Proved by its
    /// directory, which was read to its end and does not have it.
    pub fn missing(&self, name: &Path) -> Option<PathBuf> {
        // A caseless disk also ignores how Unicode composes a name.
        if cfg!(target_os = "macos") && !name.as_os_str().is_ascii() {
            return None;
        }
        let rel = &fold(name);
        if self.claimed(rel) {
            return None;
        }
        let mut dir = PathBuf::new();
        for (depth, part) in rel.iter().enumerate() {
            if !self.names.read.get(dir.as_os_str())?.contains(part) {
                return Some(name.iter().take(depth + 1).collect());
            }
            dir.push(part);
        }
        None
    }
}

impl Listing {
    /// Call before the run is sent. `None` is no knowledge, never an empty tree.
    pub(crate) fn launch(&self, watch: &mut Watch) -> Option<Launch> {
        self.read_launch(TOTAL, Some(watch)).ok().flatten()
    }

    /// A guest still needs its own file proof. For a listing we can give a new
    /// reader the same local view a keyed reader had (032-1106), never a look
    /// from a later revision, even if a writer delayed the send.
    pub(crate) fn launch_there(&self, ledger: &Ledger, epoch: u64) -> Option<Launch> {
        let now = clock()?;
        Some(Launch {
            root: self.repo.root.clone(),
            names: self.names.clone()?,
            read: vec![],
            stood: HashSet::new(),
            shared: BTreeSet::new(),
            beside: BTreeSet::new(),
            // The lane can run it here after all (`Outcomes::own_scratch`).
            git: Git::settled(&self.repo.root),
            never: HashSet::new(),
            views: if epoch == ledger.epoch() {
                self.guest_views(ledger).unwrap_or_default()
            } else {
                HashMap::new()
            },
            began: now,
            there: Some(now),
            folded: OnceLock::new(),
        })
    }

    /// Unknown, linked, absent, nested and ignored directories prove nothing.
    /// A failure of this extra check costs the same retry as a cold listing.
    fn guest_views(&self, ledger: &Ledger) -> io::Result<HashMap<PathId, String>> {
        let mut input = Vec::new();
        let mut views = HashMap::new();
        for &id in self.named.iter().flatten() {
            let Some(Some(read)) = self.views.get(&Some(id)) else {
                continue;
            };
            if read.absent() || read.nested() {
                continue;
            }
            let name = bare(ledger, Some(id))?;
            if let Some(hash) = self.hash(ledger, &format!("{name}/")) {
                input.extend_from_slice(b"./");
                input.extend_from_slice(name.as_bytes());
                input.push(0);
                views.insert(id, hash.to_owned());
            }
        }
        for id in git::ignored(&self.repo.tree()?, ledger, &input)? {
            views.remove(&id);
        }
        Ok(views)
    }

    pub(super) fn read_launch(
        &self,
        total: usize,
        watch: Option<&mut Watch>,
    ) -> io::Result<Option<Launch>> {
        let Some(names) = self.names.clone() else {
            return Ok(None);
        };
        let Some(began) = clock() else {
            return Ok(None);
        };
        let root = Root::open(&self.repo.root)?;
        let git = Git::settled(&self.repo.root);
        let mut walk = Walk {
            opaque: &names.opaque,
            left: total,
            read: vec![],
            watch,
        };
        walk.read(PathBuf::new(), root.fd.try_clone()?, 0)?;
        let read = walk.read;
        root.verify(&self.repo.root)?;
        Ok(Some(Launch {
            root: self.repo.root.clone(),
            names,
            read,
            stood: HashSet::new(),
            shared: BTreeSet::new(),
            beside: BTreeSet::new(),
            git,
            never: HashSet::new(),
            views: HashMap::new(),
            began,
            there: None,
            folded: OnceLock::new(),
        }))
    }
}
