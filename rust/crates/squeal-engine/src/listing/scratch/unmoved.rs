//! 032-784. What a run asked the disk, and what the disk proves to have been
//! the same all the time. The runner's report is not asked who wrote: it names
//! no write of a child process or of another program.
use super::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Which folder or file it is, and when what is in it last changed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Stamp([i64; 6]);

impl Stamp {
    pub fn of(fd: &OwnedFd) -> io::Result<Self> {
        Ok(Self::new(&fs::fstat(fd)?))
    }

    // The nanoseconds are unsigned on Linux and an i64 on macOS.
    #[allow(clippy::unnecessary_cast)]
    pub(in crate::listing) fn new(s: &fs::Stat) -> Self {
        Self([
            s.st_dev as i64,
            s.st_ino as i64,
            s.st_mtime,
            s.st_mtime_nsec as i64,
            s.st_ctime,
            s.st_ctime_nsec as i64,
        ])
    }

    /// Taken at launch, before the entries are read. None if they changed just
    /// now: the disk counts time in steps, so the next change can look the same.
    /// Nor where it counts whole seconds: the change time, which nobody can set,
    /// shows that.
    pub fn settled(fd: &OwnedFd) -> Option<Self> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        Self::of(fd).ok()?.proof(now)
    }

    pub(in crate::listing) fn proof(self, now: Duration) -> Option<Self> {
        const STEP: Duration = Duration::from_millis(50);
        let at =
            |s: i64, ns: i64| Some(Duration::new(s.try_into().ok()?, ns.try_into().ok()?) + STEP);
        let [_, _, m, m_ns, c, c_ns] = self.0;
        (c_ns != 0 && at(m, m_ns)?.max(at(c, c_ns)?) < now).then_some(self)
    }
}

/// Why a `HEAD` that says what the key says did so all the time (032-1021).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Git {
    /// The run is on a machine. Squeal writes no repository there meanwhile
    /// (`GitLease`), and the run tells what it found.
    There,
    /// The file `.git` of a linked worktree, and the file `HEAD`, each if there
    /// is one.
    Here([Option<Stamp>; 2]),
}

impl Git {
    fn look(root: &Path) -> io::Result<Self> {
        let of = |path: &Path| match fs::lstat(path) {
            Ok(s) => Ok(Some(s)),
            Err(rustix::io::Errno::NOENT) => Ok(None),
            Err(e) => Err(e),
        };
        let file = |s: &fs::Stat| fs::FileType::from_raw_mode(s.st_mode).is_file();
        let pointer = of(&root.join(".git"))?.filter(file);
        let head = match squeal_store::layout::git_dir_of(root)? {
            Some(dir) => of(&dir.join("HEAD"))?,
            None => None,
        };
        Ok(Self::Here(
            [pointer, head].map(|s| s.map(|s| Stamp::new(&s))),
        ))
    }

    /// At launch, as `Stamp::settled`.
    pub(super) fn settled(root: &Path) -> Option<Self> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        let git = Self::look(root).ok()?;
        let Self::Here(stamps) = git else { return None };
        let mut stamps = stamps.into_iter().flatten();
        stamps.all(|s| s.proof(now).is_some()).then_some(git)
    }

    fn stands(&self, root: &Path) -> bool {
        *self == Self::There || Self::look(root).is_ok_and(|now| now == *self)
    }
}

/// Reads of one test file that say nothing new.
#[derive(Default)]
pub(crate) struct Unmoved {
    /// In `rewritten`, and a folder at launch: `mkdir -p` on an old one. The run
    /// did not list it.
    pub folders: HashSet<String>,
    /// Names that nothing had at launch, each with the folder that lacks its
    /// topmost part. As long as that one does not change, nothing has it.
    pub absent: HashMap<String, (PathBuf, Stamp)>,
    /// None: nobody can tell if `HEAD` moved.
    pub git: Option<Git>,
}

impl Unmoved {
    /// When the run is judged. An error is no proof.
    pub fn settle(&mut self, root: &Path) {
        self.git = self.git.filter(|git| git.stands(root));
        if self.folders.is_empty() && self.absent.is_empty() {
            return;
        }
        let Ok(root) = Root::open(root) else {
            self.folders.clear();
            self.absent.clear();
            return;
        };
        let folder = |rel: &Path| match root.inspect(rel) {
            Ok(Entry::Directory(fd)) => Some(fd),
            _ => None,
        };
        self.folders.retain(|p| folder(Path::new(p)).is_some());
        self.absent.retain(|_, (dir, stamp)| {
            folder(dir).is_some_and(|fd| Stamp::of(&fd).is_ok_and(|now| now == *stamp))
        });
    }
}

/// Names a run asked for that no pass has looked at yet.
pub(super) fn unseen<'a>(ledger: &Ledger, row: &'a Value) -> Vec<&'a str> {
    let seen = |p: &&str| {
        let id = ledger.paths().lookup(p.as_bytes());
        id.is_some_and(|id| ledger.moved_at(id).is_some())
    };
    let paths = strings(row, "paths").filter(|p| *p != ".git" && !seen(p));
    paths.collect()
}

impl Launch {
    /// The folder that lacks `top`, if its entries had settled.
    pub(super) fn lacks(&self, top: &Path) -> Option<(PathBuf, Stamp)> {
        let dir = top.parent()?;
        let read = self.read.iter().find(|f| f.rel == dir)?;
        Some((read.rel.clone(), read.stamp?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_that_a_later_change_can_have_too_is_no_proof() {
        let now = Duration::new(100, 500_000_000);
        for (m, c, proves) in [
            ((90, 7), (90, 7), true),
            // Anybody can set the first one, as an unpacked archive does.
            ((90, 0), (90, 7), true),
            ((100, 449_000_000), (90, 7), true),
            // Changed just now.
            ((90, 7), (100, 451_000_000), false),
            ((100, 451_000_000), (90, 7), false),
            ((200, 7), (90, 7), false),
            // The disk counts whole seconds, and a change can follow in this one.
            ((100, 0), (100, 0), false),
            ((90, 0), (90, 0), false),
        ] {
            let stamp = Stamp([1, 2, m.0, m.1, c.0, c.1]);
            let proof = stamp.proof(now);
            assert_eq!(proof, proves.then_some(stamp), "{m:?} {c:?}");
        }
    }
}
