//! Record the inputs used by the key reader itself. Replaying the same stat,
//! listing and absence probes validates npm and pnpm's private graph decisions
//! without duplicating their parsers or hashing a clean install again.
use super::{RACY_WINDOW_MS, Stat, now, read_regular};
use crate::tree_install::LOCKFILES;
use squeal_keys::packages::{EntryKind, InstallSource, installed_dependencies};
use std::{
    cell::{Cell, OnceCell, RefCell},
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

const INSTALLED: &[&str] = &[
    "node_modules/.package-lock.json",
    "node_modules/.yarn-state.yml",
    ".pnp.cjs",
    ".pnp.js",
    "node_modules/.yarn-integrity",
    "node_modules/.pnpm/lock.yaml",
    ".rush/temp/shrinkwrap-deps.json",
    "bun.lock",
    "bun.lockb",
];
pub fn touches_installed(path: &str) -> bool {
    ["node_modules", "patches", ".yarn/patches", ".rush"]
        .iter()
        .any(|&p| path == p || path.strip_prefix(p).is_some_and(|s| s.starts_with('/')))
        || INSTALLED.iter().any(|&p| {
            path.strip_suffix(p)
                .is_some_and(|s| s.is_empty() || s.ends_with('/'))
        })
        || LOCKFILES.contains(&path.trim_end_matches('/').rsplit('/').next().unwrap())
}

pub struct InstalledFingerprintCache {
    root: PathBuf,
    cached: Option<(String, Vec<Probe>)>,
}
impl InstalledFingerprintCache {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.into(),
            cached: None,
        }
    }
    pub fn clear(&mut self) {
        self.cached = None
    }
    pub fn on_invalidate(&mut self, paths: &[impl AsRef<str>]) {
        if paths.iter().any(|p| touches_installed(p.as_ref())) {
            self.clear()
        }
    }
    pub fn fingerprint(&mut self) -> io::Result<String> {
        self.fingerprint_at(now())
    }
    pub fn fingerprint_at(&mut self, at: f64) -> io::Result<String> {
        let mut disk = Disk::new(&self.root, at)?;
        if let Some((fp, probes)) = &self.cached
            && disk.valid(probes)?
        {
            return Ok(fp.clone());
        }
        self.clear();
        let fingerprint = disk.fingerprint()?;
        if disk.cacheable.get() {
            let probes = disk.probes.take();
            if disk.valid(&probes)? {
                self.cached = Some((fingerprint.clone(), probes));
            }
        }
        Ok(fingerprint)
    }
}
pub fn installed_fingerprint(root: &Path) -> io::Result<String> {
    let mut disk = Disk::new(root, now())?;
    disk.cacheable.set(false);
    disk.fingerprint()
}

#[derive(PartialEq)]
enum Probe {
    Stat(String, Option<Stat>),
    StableAt(f64),
    List(String, Vec<(String, EntryKind)>),
}
struct Disk {
    root: PathBuf,
    at: f64,
    cacheable: Cell<bool>,
    probes: RefCell<Vec<Probe>>,
    failure: OnceCell<io::Error>,
}
fn optional<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(None)
        }
        result => result.map(Some),
    }
}
impl Disk {
    fn new(root: &Path, at: f64) -> io::Result<Self> {
        Ok(Self {
            root: root.canonicalize()?,
            at,
            cacheable: Cell::new(true),
            probes: RefCell::default(),
            failure: OnceCell::new(),
        })
    }
    // The compatibility readers can turn failed listings into empty ones or
    // unreadable manifests into nulls. Never publish a key from such a read.
    fn fingerprint(&mut self) -> io::Result<String> {
        let result = installed_dependencies(self, "").map(|installed| {
            if installed.note.is_some() {
                self.cacheable.set(false);
            }
            installed.fingerprint
        });
        self.failure.take().map_or(result, Err)
    }
    fn checked<T>(&self, path: &str, result: io::Result<T>) -> io::Result<T> {
        result.inspect_err(|e| {
            self.failure
                .get_or_init(|| io::Error::new(e.kind(), format!("install {path}: {e}")));
        })
    }
    fn valid(&self, probes: &[Probe]) -> io::Result<bool> {
        for probe in probes {
            let matches = match probe {
                Probe::Stat(path, expected) => &self.stat(path)? == expected,
                Probe::List(path, expected) => &self.list(path)? == expected,
                Probe::StableAt(earliest) => self.at >= *earliest,
            };
            if !matches || !self.cacheable.get() {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn remember(&self, probe: Probe) {
        if self.cacheable.get() {
            self.probes.borrow_mut().push(probe)
        }
    }
    // Never cache through a symlink. Follow links only when reading
    // bytes, not when testing package folder times or reading a link target.
    fn resolve(&self, path: &str, follow: bool) -> io::Result<PathBuf> {
        let mut at = self.root.clone();
        let mut parts = Path::new(path).components().peekable();
        while let Some(part) = parts.next() {
            let std::path::Component::Normal(name) = part else {
                return Err(io::Error::other(format!("invalid install path {path}")));
            };
            at.push(name);
            if (follow || parts.peek().is_some()) && fs::symlink_metadata(&at)?.is_symlink() {
                self.cacheable.set(false);
                at = at.canonicalize()?;
                // Packages may be a link to anywhere, as for Node (032-603).
                let packages = path.split('/').any(|part| part == "node_modules");
                if !packages && !at.starts_with(&self.root) {
                    return Err(io::Error::other(format!(
                        "install path escapes worktree: {path}"
                    )));
                }
            }
        }
        Ok(at)
    }
    fn stat(&self, path: &str) -> io::Result<Option<Stat>> {
        optional(self.resolve(path, false).and_then(fs::symlink_metadata))
            .map(|m| m.as_ref().map(Stat::from))
    }
    fn observe(&self, path: &str) -> io::Result<Option<Stat>> {
        let stat = self.checked(path, self.stat(path))?;
        self.remember(Probe::Stat(path.into(), stat.clone()));
        Ok(stat)
    }
    fn list(&self, path: &str) -> io::Result<Vec<(String, EntryKind)>> {
        // Optional package roots need not be directories. Once opened, even
        // a missing entry is a failed observation, not an absent directory.
        let dir = self.resolve(path, true).and_then(fs::read_dir);
        let Some(entries) = self.checked(path, optional(dir))? else {
            return Err(io::ErrorKind::NotFound.into());
        };
        let mut names = vec![];
        for entry in entries {
            let entry = self.checked(path, entry)?;
            // InstallSource addresses UTF-8 paths. Lossy conversion would
            // open a different sibling if a literal U+FFFD name exists.
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let kind = self.checked(path, entry.file_type())?;
            let kind = if kind.is_file() {
                EntryKind::File
            } else if kind.is_dir() {
                EntryKind::Directory
            } else if kind.is_symlink() {
                EntryKind::Link
            } else {
                EntryKind::Other
            };
            names.push((name, kind));
        }
        names.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(names)
    }
    fn read_file(&self, path: &str) -> io::Result<Option<Vec<u8>>> {
        let Some(stat) = self.observe(path)? else {
            return Ok(None);
        };
        self.remember(Probe::StableAt(stat.mtime + RACY_WINDOW_MS));
        let Some(at) = optional(self.resolve(path, true))? else {
            return Ok(None);
        };
        if !fs::metadata(&at)?.is_file() {
            return Ok(None);
        }
        read_regular(&at).map(Some)
    }
}
impl InstallSource for Disk {
    fn read(&self, path: &str) -> io::Result<Option<Vec<u8>>> {
        self.checked(path, self.read_file(path))
    }
    fn entries(&self, path: &str) -> io::Result<Vec<(String, EntryKind)>> {
        if self.observe(path)?.is_none() {
            return Err(io::ErrorKind::NotFound.into());
        }
        let list = self.list(path)?;
        self.remember(Probe::List(path.into(), list.clone()));
        Ok(list)
    }
    fn patch_directory_id(&self, path: &str) -> io::Result<Option<String>> {
        if self.observe(path)?.is_none() {
            return Ok(None);
        }
        let Some(at) = optional(self.resolve(path, true))? else {
            return Ok(None);
        };
        let m = fs::metadata(at)?;
        Ok(m.is_dir().then(|| format!("{}:{}", m.dev(), m.ino())))
    }
    fn modified(&self, path: &str) -> io::Result<Option<f64>> {
        Ok(self.observe(path)?.map(|s| s.mtime))
    }
    fn read_link(&self, path: &str) -> io::Result<String> {
        self.cacheable.set(false);
        fs::read_link(self.resolve(path, false)?)?
            .into_os_string()
            .into_string()
            .map_err(|_| io::Error::other(format!("non-UTF-8 link at {path}")))
    }
}
