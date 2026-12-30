//! A fresh disk observation for one project's install and its lazy scans.
mod boundary;
#[cfg(test)]
mod faults;
mod folder;
mod layout;
pub(crate) use layout::Layout;
mod outside;
mod root;
#[cfg(test)]
mod root_tests;
mod written;

use crate::revision::FileStat;
pub(crate) use boundary::Boundary;
pub(crate) use outside::Folders;
use root::{DIRECTORY, READ, Root};
use rustix::fs::{AtFlags, Dir, FileType, Mode, Stat, openat, readlinkat, statat};
use squeal_keys::{
    js::stat_ms,
    packages::{EntryKind, InstallSource, LOCKFILES, ReadLinked},
};
use std::{
    cell::{OnceCell, RefCell},
    collections::BTreeSet,
    ffi::OsStr,
    fs::File,
    io::{self, Read},
    os::{fd::OwnedFd, unix::fs::MetadataExt},
    path::{Path, PathBuf},
    rc::Rc,
    sync::LazyLock,
};
pub(crate) use written::{Before, Open, held, is_watched, watch};

thread_local! {
    static READINGS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How often the packages of a project were read on this thread, each time
/// from the disk.
pub fn package_readings() -> u64 {
    READINGS.get()
}

#[derive(Default)]
pub(crate) struct PatchPaths {
    pub components: BTreeSet<PathBuf>,
    pub subtrees: BTreeSet<PathBuf>,
    pub inodes: BTreeSet<u64>,
    pub unbounded: bool,
}

impl PatchPaths {
    fn record_file(&mut self, inode: u64) {
        // A new hard link can appear after selection even for a single-link file.
        const MAX_INODES: usize = 65_536;
        if self.unbounded {
            return;
        }
        self.inodes.insert(inode);
        if inode == 0 || self.inodes.len() > MAX_INODES {
            self.unbounded = true;
            self.inodes.clear();
        }
    }
}

/// Once, as it reads the user database where the variable is not set, and each
/// link asks for it.
static HOME: LazyLock<Option<PathBuf>> = LazyLock::new(std::env::home_dir);

/// Construct once per observation. Check [`Self::finish`] after the last
/// dependency segment: compatibility readers can turn I/O errors into bytes.
pub struct DiskInstall {
    root: Root,
    failure: OnceCell<io::Error>,
    patches: RefCell<PatchPaths>,
    first_read: OnceCell<String>,
    links: RefCell<layout::Links>,
    patch_root: OnceCell<PathBuf>,
    /// The worktree, for a source that reads from the file system's root.
    worktree: Option<PathBuf>,
    /// The same for one that reads from the worktree, on the first link.
    real: OnceCell<PathBuf>,
    folders: Rc<RefCell<Folders>>,
    /// Not what this one holds.
    apart: Option<String>,
    /// Not what these hold now, but what they did.
    held: Rc<Folders>,
    #[cfg(test)]
    fault: Option<(&'static str, rustix::io::Errno)>,
}

impl DiskInstall {
    pub fn new(root: &Path) -> io::Result<Self> {
        Ok(Self {
            root: Root::new(root).map_err(|e| {
                io::Error::new(e.kind(), format!("install root {}: {e}", root.display()))
            })?,
            failure: OnceCell::new(),
            patches: RefCell::default(),
            first_read: OnceCell::new(),
            links: RefCell::default(),
            patch_root: OnceCell::new(),
            worktree: None,
            real: OnceCell::new(),
            folders: Rc::default(),
            apart: None,
            held: Rc::default(),
            #[cfg(test)]
            fault: None,
        })
    }

    /// Consuming the source requires dropping all lazy graphs first.
    /// A retry must start a new observation, never clear this failure.
    pub fn finish(self) -> io::Result<()> {
        self.failure.into_inner().map_or(Ok(()), Err)
    }

    pub(crate) fn apart(mut self, folder: Option<&str>) -> Self {
        self.apart = folder.map(str::to_owned);
        self
    }

    pub(crate) fn held(mut self, folders: &Folders) -> Self {
        self.held = Rc::new(folders.clone());
        self
    }

    /// The linked folders of all reads until now.
    pub(crate) fn folders(&self) -> Folders {
        self.folders.borrow().clone()
    }

    pub(crate) fn finish_patches(self) -> io::Result<PatchPaths> {
        let paths = self.patches.take();
        self.finish()?;
        Ok(paths)
    }

    // Keep the search through the disk winner, including failed probes.
    // An earlier probe may be the winner in Git. Anything later cannot
    // affect a matching install. This evidence never enters a key.
    pub(crate) fn installed_inputs(&self, candidates: &[String]) -> Vec<String> {
        let mut paths = Vec::new();
        for path in candidates {
            paths.push(path.clone());
            if self.first_read.get() == Some(path) {
                if let Some(root) = self.patch_root.get().and_then(|r| r.to_str()) {
                    paths.push(format!("{root}/"));
                }
                break;
            }
        }
        paths
    }

    // A closure absence check is not a patch observation.
    pub(crate) fn is_directory(&self, path: &str) -> io::Result<bool> {
        let result = self.root.at(path, true, |_, _, s| {
            Ok(FileType::from_raw_mode(s.st_mode) == FileType::Directory)
        });
        Ok(self.observe("directory", path, optional(result))? == Some(true))
    }

    /// A runtime output must itself be a regular file, not a link to one.
    pub(crate) fn regular(&self, path: &str) -> io::Result<bool> {
        let result = self.root.at(path, false, |_, _, s| {
            Ok(FileType::from_raw_mode(s.st_mode) == FileType::RegularFile)
        });
        Ok(self.observe("lstat", path, optional(result))? == Some(true))
    }

    /// The times of a file, not of what a link at its place leads to.
    pub(crate) fn stat(&self, path: &str) -> io::Result<Option<FileStat>> {
        let result = (self.root).at(path, false, |_, _, s| FileStat::from_disk(&s));
        self.observe("lstat", path, optional(result))
    }

    /// Something a read of this path would find. The listing records a path
    /// outside git's scope as absent, and a key must not rest on that alone.
    /// Where a link leads out of the worktree is not read, so it can be there.
    pub(crate) fn holds(&self, path: &str) -> io::Result<bool> {
        self.check(path, None)
    }

    fn check(&self, path: &str, missing: Option<&mut String>) -> io::Result<bool> {
        let result = self.root.walk(path, true, None, missing, |_, _, s| {
            Ok(FileType::from_raw_mode(s.st_mode) != FileType::Directory)
        });
        match optional(result) {
            Err(e) if root::escapes(&e) => Ok(true),
            result => Ok(self.observe("look for", path, result)? == Some(true)),
        }
    }

    /// One project input scan only: remember the last missing parent, with
    /// its slash. No result or directory handle survives to the next scan.
    pub(crate) fn absence_checks(&self) -> impl FnMut(&str) -> io::Result<bool> + '_ {
        let mut missing = String::new();
        move |path| {
            if !missing.is_empty() && path.starts_with(&missing) {
                return self
                    .observe("look for", path, crate::paths::validate(path.as_bytes()))
                    .map(|()| false);
            }
            missing.clear();
            self.check(path, Some(&mut missing))
        }
    }

    /// `own`: of a linked folder, the files that the runs write themselves.
    fn look(&self, path: &str, own: Option<&BTreeSet<String>>) -> io::Result<folder::Look> {
        let path = path.trim_start_matches('/');
        self.root.at(path, true, |dir, name, stat| {
            if FileType::from_raw_mode(stat.st_mode) != FileType::Directory {
                return Err(io::ErrorKind::NotADirectory.into());
            }
            folder::look(dir, name, own).map_err(changed)
        })
    }

    fn observe<T>(&self, op: &str, path: &str, result: io::Result<T>) -> io::Result<T> {
        result.map_err(|e| {
            let fault = Fault {
                text: format!("install {op} {path}: {e}"),
                packages: is_install(path),
            };
            self.failure
                .get_or_init(|| io::Error::new(e.kind(), fault.clone()));
            io::Error::new(e.kind(), fault)
        })
    }
}

/// Not one of the source files that a key step reads the same way.
fn is_install(path: &str) -> bool {
    path.split('/').any(|part| {
        matches!(part, "node_modules" | "patches")
            || LOCKFILES
                .iter()
                .any(|(lock, _)| lock.split('/').next() == Some(part))
    })
}

#[derive(Clone, Debug)]
struct Fault {
    text: String,
    packages: bool,
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}
impl std::error::Error for Fault {}

/// For a person, when this error says that the packages cannot be read. A
/// folder that only changed meanwhile is read again.
pub(crate) fn unreadable(e: &io::Error) -> Option<String> {
    let fault: &Fault = e.get_ref()?.downcast_ref()?;
    (fault.packages && e.kind() != io::ErrorKind::WouldBlock)
        .then(|| format!("{UNREADABLE}{fault}"))
}
const UNREADABLE: &str = "the packages of this worktree cannot be read: ";

/// The same for packages that are a link to nothing, which reads as none.
pub(crate) fn dangling(root: &Path) -> Option<String> {
    let link = root.join("node_modules");
    let target = link.read_link().ok()?;
    let missing = link.metadata().is_err_and(|e| is_absent(&e));
    let target = target.display();
    missing.then(|| format!("{UNREADABLE}node_modules is a link to {target}, which is not there"))
}

/// A lockfile that the fingerprint of the install answers for, wherever it is.
/// The listing does not look behind a link and holds it as absent (032-603).
pub(crate) fn lockfile(path: &str) -> bool {
    LOCKFILES.iter().any(|(lock, _)| {
        lock.starts_with("node_modules/")
            && (path.strip_suffix(lock)).is_some_and(|dir| dir.is_empty() || dir.ends_with('/'))
    })
}

fn is_absent(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

// Absence *after* observing a file or directory is not optional absence.
fn changed(e: io::Error) -> io::Error {
    if is_absent(&e) {
        io::Error::new(io::ErrorKind::WouldBlock, e)
    } else {
        e
    }
}

fn optional<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Err(e) if is_absent(&e) => Ok(None),
        other => other.map(Some),
    }
}

impl InstallSource for DiskInstall {
    fn read(&self, path: &str) -> io::Result<Option<Vec<u8>>> {
        let result = self.root.at(path, true, |dir, name, stat| {
            let Some((bytes, inode)) = read_file(dir, name, stat).map_err(changed)? else {
                return Ok(None);
            };
            self.first_read.get_or_init(|| {
                if self.worktree.is_none() {
                    READINGS.set(READINGS.get() + 1);
                }
                path.to_owned()
            });
            if self
                .patch_root
                .get()
                .is_some_and(|root| Path::new(path).starts_with(root))
            {
                self.patches.borrow_mut().record_file(inode);
            }
            Ok(Some(bytes))
        });
        self.observe("read", path, optional(result))
            .map(Option::flatten)
    }

    fn entries(&self, path: &str) -> io::Result<Vec<(String, EntryKind)>> {
        let result = self.root.at(path, true, |dir, name, stat| {
            #[cfg(test)]
            if let Some((at, cause)) = self.fault
                && at == path
            {
                return Err(cause.into());
            }
            if FileType::from_raw_mode(stat.st_mode) != FileType::Directory {
                return Err(io::ErrorKind::NotADirectory.into());
            }
            list(dir, name).map_err(changed)
        });
        // Unlike an empty directory, absence tells lazy package scans to
        // choose the opaque fallback. It is normal for optional scopes.
        match result {
            Err(e) if is_absent(&e) => Err(e),
            result => self.observe("list", path, result),
        }
    }

    fn patch_directory_id(&self, path: &str) -> io::Result<Option<String>> {
        // add_patches visits the logical root first, then reads all files below it.
        self.patch_root.get_or_init(|| path.into());
        let result = self.root.walk(
            path,
            true,
            Some(&mut self.patches.borrow_mut()),
            None,
            |_, _, s| {
                Ok((FileType::from_raw_mode(s.st_mode) == FileType::Directory)
                    .then(|| format!("{}:{}", s.st_dev, s.st_ino)))
            },
        );
        self.observe("patch directory", path, optional(result))
            .map(Option::flatten)
    }

    fn modified(&self, path: &str) -> io::Result<Option<f64>> {
        let result = self.root.at(path, false, |_, _, s| {
            fn nanos(n: impl TryInto<i64>) -> io::Result<i64> {
                n.try_into()
                    .map_err(|_| io::Error::other("invalid stat nanoseconds"))
            }
            Ok(stat_ms(s.st_mtime, nanos(s.st_mtime_nsec)?))
        });
        self.observe("lstat", path, optional(result))
    }

    fn read_link(&self, path: &str) -> io::Result<String> {
        let result = self.root.at(path, false, |dir, name, _| {
            let target = readlinkat(dir, name, Vec::new())?;
            target
                .into_string()
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
        });
        self.observe("readlink", path, result)
    }

    fn linked(&self, path: &str, read: &mut ReadLinked<'_>) -> io::Result<()> {
        // Only a name: the reads below find a change that comes after it.
        let real = self.observe("link", path, optional(real_path(&self.root.join(path))))?;
        self.links.borrow_mut().insert(path.into(), real.clone());
        let Some(real) = real else { return Ok(()) };
        let worktree = match self.worktree.as_ref().or(self.real.get()) {
            Some(known) => known,
            None => {
                let found = self.observe("worktree", path, self.root.path().canonicalize())?;
                self.real.get_or_init(|| found)
            }
        };
        if real.starts_with(worktree) {
            return Ok(());
        }
        let dir = real.to_str().ok_or(io::ErrorKind::InvalidData)?;
        // Nobody means all of it as one package (032-613).
        if worktree.starts_with(&real) || HOME.as_ref() == Some(&real) {
            let mut folders = self.folders.borrow_mut();
            folders.refused.insert(dir.to_owned(), path.to_owned());
            return Ok(());
        }
        let mut outside = Self::new(Path::new("/"))?;
        outside.worktree = Some(worktree.clone());
        outside.folders = Rc::clone(&self.folders);
        outside.apart.clone_from(&self.apart);
        outside.held = Rc::clone(&self.held);
        let result = read(dir.trim_start_matches('/'), &outside);
        self.observe("linked folder", path, outside.finish().and(result))
    }

    fn folder(&self, path: &str) -> io::Result<String> {
        let dir = format!("/{path}");
        if self.worktree.is_some() {
            if self.apart.as_ref() == Some(&dir) {
                return Ok("apart".into());
            }
            if let Some((digest, _)) = self.held.read.get(&dir) {
                return Ok(digest.clone());
            }
        }
        let result = match self.worktree {
            Some(_) => written::read(self, &dir),
            None => self.look(path, None),
        };
        match result {
            Err(e) if is_absent(&e) => Err(e),
            result => {
                let look = self.observe("folder", path, result)?;
                if self.worktree.is_some() {
                    let mut folders = self.folders.borrow_mut();
                    folders.read.insert(dir, (look.digest.clone(), look.last));
                }
                Ok(look.digest)
            }
        }
    }
}

/// As `canonicalize`, which asks for each part of the path by itself.
fn real_path(path: &Path) -> io::Result<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        use rustix::fs::{CWD, OFlags};
        use std::os::fd::AsRawFd as _;
        let at = openat(CWD, path, OFlags::PATH | OFlags::CLOEXEC, Mode::empty())?;
        let name = std::fs::read_link(format!("/proc/self/fd/{}", at.as_raw_fd()));
        // One that went meanwhile has another name there, or none.
        if let Ok(name) = name
            && let Ok(now) = std::fs::symlink_metadata(&name)
            && let Ok(then) = rustix::fs::fstat(&at)
            && (now.dev(), now.ino()) == (then.st_dev, then.st_ino)
        {
            return Ok(name);
        }
    }
    path.canonicalize()
}

fn list(parent: &OwnedFd, name: &OsStr) -> io::Result<Vec<(String, EntryKind)>> {
    let fd = openat(parent, name, DIRECTORY, Mode::empty())?;
    let mut entries = Vec::new();
    for item in Dir::read_from(&fd)? {
        let item = item?;
        let name = item
            .file_name()
            .to_str()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if matches!(name, "." | "..") {
            continue;
        }
        let mut kind = item.file_type();
        if kind == FileType::Unknown {
            kind = FileType::from_raw_mode(statat(&fd, name, AtFlags::SYMLINK_NOFOLLOW)?.st_mode);
        }
        let kind = match kind {
            FileType::Directory => EntryKind::Directory,
            FileType::RegularFile => EntryKind::File,
            FileType::Symlink => EntryKind::Link,
            _ => EntryKind::Other,
        };
        entries.push((name.to_owned(), kind));
    }
    Ok(entries)
}

fn read_file(dir: &OwnedFd, name: &OsStr, stat: Stat) -> io::Result<Option<(Vec<u8>, u64)>> {
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Ok(None);
    }
    let file = File::from(openat(dir, name, READ, Mode::empty())?);
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let mut bytes = vec![];
    file.take(
        meta.len()
            .checked_add(1)
            .ok_or(io::ErrorKind::FileTooLarge)?,
    )
    .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != meta.len() {
        return Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "size changed while reading",
        ));
    }
    Ok(Some((bytes, meta.ino())))
}
