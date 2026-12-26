//! One nonblocking read per step. No reader thread or userspace event queue.
use super::{Feed, Loss, MAX_PATH, Rules, native::Root};
use rustix::fs::{
    Dir, FileType,
    inotify::{self, CreateFlags, ReadFlags as Event, WatchFlags as Mask},
};
use rustix::io::Errno;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

#[cfg(test)]
use super::limits::{add_watch, init};
#[cfg(not(test))]
use inotify::{add_watch, init};

const MOVED: Event = Event::CREATE
    .union(Event::MOVED_FROM)
    .union(Event::MOVED_TO)
    .union(Event::DELETE);

pub(super) struct Native {
    pub root: Root,
    path: PathBuf,
    fd: OwnedFd,
    // Watch descriptors are per inotify instance. Hard links share one.
    names: BTreeMap<u32, Vec<PathBuf>>,
    /// Folders of `names` behind a link. Only exact inputs in them are news.
    behind: BTreeSet<PathBuf>,
    /// The user has no watch left (ENOSPC): `names` is a part of the tree.
    refused: bool,
}

impl Native {
    /// Readable while the kernel has events for `pump`.
    pub fn input(&self) -> Option<BorrowedFd<'_>> {
        Some(self.fd.as_fd())
    }

    pub fn new(path: &Path, spec: &Rules) -> io::Result<Self> {
        let mut native = Self {
            root: Root::open(path)?,
            path: path.to_owned(),
            fd: init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?,
            names: BTreeMap::new(),
            behind: BTreeSet::new(),
            refused: false,
        };
        native.add_tree(PathBuf::new(), spec, &mut 2_000_000)?;
        Ok(native)
    }

    pub fn refused(&self) -> bool {
        self.refused
    }

    fn register(&mut self, path: &Path, file: &OwnedFd, mask: Mask) -> io::Result<()> {
        // inotify has no add_watch_at. Follow only the kernel link to the
        // descriptor just opened with NOFOLLOW, never the worktree name.
        let pinned = format!("/proc/self/fd/{}", file.as_raw_fd());
        let wd = match add_watch(
            &self.fd,
            pinned,
            mask | Mask::MODIFY
                | Mask::ATTRIB
                | Mask::CLOSE_WRITE
                | Mask::DELETE_SELF
                | Mask::MOVE_SELF,
        ) {
            Err(Errno::NOSPC) => {
                self.refused = true;
                return Ok(());
            }
            wd => wd.map_err(|e| io::Error::other(format!("inotify {}: {e}", path.display())))?,
        };
        let names = self
            .names
            .entry(u32::try_from(wd).map_err(io::Error::other)?)
            .or_default();
        if !names.iter().any(|name| name == path) {
            names.push(path.to_owned());
        }
        Ok(())
    }

    pub fn link(&mut self, path: &Path, file: OwnedFd) -> io::Result<()> {
        self.register(path, &file, Mask::empty())
    }

    /// `dir` is, or is behind, a link to packages. Watch the folder of each
    /// exact input there and nothing else: another worktree may use them too.
    fn add_behind(&mut self, dir: &Path, spec: &Rules) -> io::Result<()> {
        let dirs: BTreeSet<_> = spec.packages(dir).filter_map(Path::parent).collect();
        for dir in dirs {
            // Missing or closed: the periodic pass still compares the install.
            let Ok(file) = std::fs::File::open(self.path.join(dir)) else {
                continue;
            };
            if file.metadata()?.is_dir() {
                let mask = Mask::ONLYDIR | Mask::CREATE | Mask::DELETE | Mask::MOVE;
                self.register(dir, &file.into(), mask)?;
                self.behind.insert(dir.to_owned());
            }
        }
        Ok(())
    }

    fn add_tree(&mut self, start: PathBuf, spec: &Rules, budget: &mut usize) -> io::Result<()> {
        let mut todo = vec![start];
        while let Some(path) = todo.pop() {
            if self.refused {
                break; // no more of them: full passes look at the rest
            }
            if !path.as_os_str().is_empty() && !spec.includes(&path) && !spec.extra_below(&path) {
                continue;
            }
            if path.as_os_str().len() > MAX_PATH {
                return Err(io::Error::other("watch path too long"));
            }
            let dir = match self.root.directory(&path) {
                Ok(dir) if dir.above && !spec.extra_below(&path) && !spec.extra(&path) => continue,
                Ok(dir) => dir,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) if e.kind() == io::ErrorKind::NotADirectory => {
                    self.add_behind(&path, spec)?;
                    continue;
                }
                Err(e) => return Err(e),
            };
            self.register(
                &path,
                &dir.fd,
                Mask::ONLYDIR | Mask::CREATE | Mask::DELETE | Mask::MOVE,
            )?;
            // Keep the boundary watch to see the marker disappear. In the
            // checkout, follow only the folders of exact inputs. Drain filters
            // what else is in them.
            let inside = dir.above || dir.nested;
            if inside && !spec.extra_below(&path) {
                continue;
            }
            for entry in Dir::new(dir.fd)? {
                *budget = budget
                    .checked_sub(1)
                    .ok_or_else(|| io::Error::other("inotify scan budget exceeded"))?;
                let entry = entry?;
                let name = entry.file_name().to_bytes();
                if matches!(name, b"." | b".." | b".git") {
                    continue;
                }
                match entry.file_type() {
                    FileType::Directory => {
                        let child = path.join(OsStr::from_bytes(name));
                        if !inside || spec.extra_below(&child) || spec.extra(&child) {
                            todo.push(child);
                        }
                    }
                    FileType::Symlink => {
                        let link = path.join(OsStr::from_bytes(name));
                        if spec.extra_below(&link) {
                            todo.push(link);
                        }
                    }
                    FileType::Unknown => {
                        return Err(io::Error::other("unknown directory entry type"));
                    }
                    _ => (),
                }
            }
        }
        Ok(())
    }

    /// One read. True: there may be more.
    pub fn pump(&mut self, feed: &mut Feed) -> io::Result<bool> {
        let mut buf = [MaybeUninit::uninit(); 16384];
        let mut read = inotify::Reader::new(&self.fd, &mut buf);
        let mut changed = BTreeSet::new();
        let mut more = true;
        loop {
            let event = match read.next() {
                Ok(event) => event,
                Err(Errno::AGAIN) => {
                    more = false;
                    break;
                }
                Err(e) => return Err(e.into()),
            };
            let flags = event.events();
            if flags.intersects(Event::QUEUE_OVERFLOW | Event::UNMOUNT) {
                feed.report_loss(Loss::Dropped);
            } else if let Ok(id) = u32::try_from(event.wd()) {
                if flags.contains(Event::IGNORED) {
                    self.names.remove(&id);
                } else if let Some(paths) = self.names.get(&id) {
                    for dir in paths {
                        if let Some(name) = event.file_name() {
                            let path = dir.join(OsStr::from_bytes(name.to_bytes()));
                            let above = feed.spec.extra_below(&path);
                            if self.behind.contains(dir) && !above && !feed.spec.extra(&path) {
                                continue;
                            }
                            feed.hint(feed.now, &path);
                            if dir.as_os_str().is_empty() && flags.intersects(MOVED) {
                                feed.entered(&path, flags.contains(Event::ISDIR));
                            }
                            // A test lists this folder. What git does not
                            // describe there is news by its name alone.
                            if flags.intersects(MOVED) && feed.spec.extra(dir) {
                                feed.hint(feed.now, dir);
                            }
                            if name.to_bytes() == b".git" && !dir.as_os_str().is_empty() {
                                changed.insert(dir.clone());
                            } else if (flags.contains(Event::ISDIR) || above)
                                && flags.intersects(MOVED)
                            {
                                changed.insert(path);
                            }
                        } else if dir.as_os_str().is_empty() {
                            if flags.intersects(Event::DELETE_SELF | Event::MOVE_SELF) {
                                feed.report_loss(Loss::Dropped);
                            }
                        } else {
                            feed.hint(feed.now, dir);
                        }
                    }
                }
            }
            if read.is_buffer_empty() {
                break;
            }
        }
        if !changed.is_empty() {
            self.refresh(changed, feed)?;
        }
        Ok(more)
    }

    fn refresh(&mut self, changed: BTreeSet<PathBuf>, feed: &mut Feed) -> io::Result<()> {
        // Remove moved-out watches (including their children) before following
        // the current tree. Rename cookies may span reads or lack a peer.
        let mut remove = Vec::new();
        for (&wd, names) in &mut self.names {
            names.retain(|p| !p.ancestors().any(|a| changed.contains(a)));
            if names.is_empty() {
                remove.push(wd);
            }
        }
        for wd in remove {
            self.names.remove(&wd);
            match inotify::remove_watch(&self.fd, wd as i32) {
                Ok(()) | Err(Errno::INVAL) => (), // already removed by the kernel
                Err(e) => return Err(e.into()),
            }
        }
        self.behind
            .retain(|p| !p.ancestors().any(|a| changed.contains(a)));
        let mut budget = 65536;
        for path in changed {
            self.add_tree(path, &feed.spec, &mut budget)?;
        }
        Ok(())
    }
}
