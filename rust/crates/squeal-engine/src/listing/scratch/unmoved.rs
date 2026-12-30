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

/// Files that must not change while a run lasts, each if there is one. None: one
/// did, or had right before.
type Still = Option<Vec<Option<Stamp>>>;

/// Why the repository said the same all the time (032-1021).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Git {
    /// The run is on a machine. Squeal writes no repository there meanwhile
    /// (`GitLease`), and the run tells what it found.
    There,
    /// For `HEAD`: that file, and the file `.git` of a linked worktree. For the
    /// settings: `config`, and the files that a plain repository has not. For
    /// the commit: the ref file of the branch.
    Here([Still; 3]),
}

impl Git {
    fn look(root: &Path) -> io::Result<Self> {
        let stamp = |path: &Path| match fs::lstat(path) {
            Ok(s) => Ok(Some(Stamp::new(&s))),
            Err(rustix::io::Errno::NOENT | rustix::io::Errno::NOTDIR) => Ok(None),
            Err(e) => Err(e),
        };
        let dir = squeal_store::layout::git_dir_of(root)?;
        let all = |names: &[&str]| -> Still {
            let dir = dir.as_ref()?;
            let stamps = names.iter().map(|name| stamp(&dir.join(name)));
            stamps.collect::<Result<_, _>>().ok()
        };
        // A folder changes with each file that git makes in it.
        let entry = root.join(".git");
        let pointer = if entry.is_dir() { None } else { stamp(&entry)? };
        let mut head = all(&["HEAD"]).unwrap_or_default();
        head.push(pointer);
        let text = dir
            .as_ref()
            .map(|dir| std::fs::read_to_string(dir.join("HEAD")));
        let text = text.and_then(Result::ok).unwrap_or_default();
        let branch = text.trim().strip_prefix("ref: ");
        Ok(Self::Here([
            Some(head),
            all(&[
                "config",
                "commondir",
                "config.worktree",
                "reftable/tables.list",
            ]),
            branch.and_then(|name| all(&[name])),
        ]))
    }

    /// At launch, as `Stamp::settled`.
    pub(super) fn settled(root: &Path) -> Option<Self> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        let Self::Here(parts) = Self::look(root).ok()? else {
            return None;
        };
        let old = |s: &Stamp| s.proof(now).is_some();
        Some(Self::Here(parts.map(|still| {
            still.filter(|stamps| stamps.iter().flatten().all(old))
        })))
    }

    /// What is still so.
    fn settle(self, root: &Path) -> Option<Self> {
        let Self::Here(parts) = self else {
            return Some(self);
        };
        let Self::Here(now) = Self::look(root).ok()? else {
            return None;
        };
        let mut now = now.into_iter();
        Some(Self::Here(parts.map(|was| {
            let same = now.next().is_some_and(|now| now == was);
            was.filter(|_| same)
        })))
    }

    /// `HEAD`, the settings, the commit.
    pub fn still(&self) -> [bool; 3] {
        match self {
            Self::There => [true; 3],
            Self::Here(parts) => parts.each_ref().map(Option::is_some),
        }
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
        self.git = self.git.take().and_then(|git| git.settle(root));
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
