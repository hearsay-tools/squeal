//! 032-784. What a run asked the disk, and what the disk proves to have been
//! the same all the time. The runner's report is not asked who wrote: it names
//! no write of a child process or of another program.
use super::*;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Which folder it is, and when its entries last changed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Stamp([i64; 6]);

impl Stamp {
    fn of(fd: &OwnedFd) -> io::Result<Self> {
        let s = fs::fstat(fd)?;
        Ok(Self([
            s.st_dev as i64,
            s.st_ino as i64,
            s.st_mtime as i64,
            s.st_mtime_nsec as i64,
            s.st_ctime as i64,
            s.st_ctime_nsec as i64,
        ]))
    }

    /// Taken at launch, before the entries are read. None if they changed just
    /// now: the disk counts time in steps, so the next change can look the same.
    pub fn settled(fd: &OwnedFd) -> Option<Self> {
        const STEP: Duration = Duration::from_millis(50);
        let stamp = Self::of(fd).ok()?;
        let at =
            |s: i64, ns: i64| Some(Duration::new(s.try_into().ok()?, ns.try_into().ok()?) + STEP);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        let [_, _, m, m_ns, c, c_ns] = stamp.0;
        (at(m, m_ns)?.max(at(c, c_ns)?) < now).then_some(stamp)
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
}

impl Unmoved {
    /// When the run is judged. An error is no proof.
    pub fn settle(&mut self, root: &Path) {
        if self.folders.is_empty() && self.absent.is_empty() {
            return;
        }
        let Ok(root) = Root::open(root) else {
            *self = Self::default();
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
