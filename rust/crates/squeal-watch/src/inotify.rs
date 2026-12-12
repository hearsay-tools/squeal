//! One nonblocking read per step. No reader thread or userspace event queue.
use super::{Feed, Loss, MAX_PATH, WatchSpec, native::Root};
use rustix::fs::{
    Dir, FileType,
    inotify::{self, CreateFlags, ReadFlags as Event, WatchFlags as Mask},
};
use rustix::io::Errno;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub(super) struct Native {
    pub root: Root,
    fd: OwnedFd,
    // Watch descriptors are per inotify instance. Hard links share one.
    names: BTreeMap<u32, Vec<PathBuf>>,
}

impl Native {
    pub fn new(path: &Path, spec: &WatchSpec) -> io::Result<Self> {
        let mut native = Self {
            root: Root::open(path)?,
            fd: inotify::init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?,
            names: BTreeMap::new(),
        };
        native.add_tree(PathBuf::new(), spec, &mut 2_000_000)?;
        Ok(native)
    }

    fn register(&mut self, path: &Path, file: &OwnedFd, mask: Mask) -> io::Result<()> {
        // inotify has no add_watch_at. Follow only the kernel link to the
        // descriptor just opened with NOFOLLOW, never the worktree name.
        let pinned = format!("/proc/self/fd/{}", file.as_raw_fd());
        let wd = inotify::add_watch(
            &self.fd,
            pinned,
            mask | Mask::MODIFY
                | Mask::ATTRIB
                | Mask::CLOSE_WRITE
                | Mask::DELETE_SELF
                | Mask::MOVE_SELF,
        )
        .map_err(|e| io::Error::other(format!("inotify {}: {e}", path.display())))?;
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

    fn add_tree(&mut self, start: PathBuf, spec: &WatchSpec, budget: &mut usize) -> io::Result<()> {
        let mut todo = vec![start];
        while let Some(path) = todo.pop() {
            if !path.as_os_str().is_empty() && !descend(spec, &path) {
                continue;
            }
            if path.as_os_str().len() > MAX_PATH {
                return Err(io::Error::other("watch path too long"));
            }
            let dir = match self.root.directory(&path, true) {
                Ok(Some(dir)) => dir,
                Ok(None) => continue,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };
            self.register(
                &path,
                &dir,
                Mask::ONLYDIR | Mask::CREATE | Mask::DELETE | Mask::MOVE,
            )?;
            // Keep the boundary watch to see the marker disappear, but never
            // descend into the checkout. Drain filters its direct children.
            if !path.as_os_str().is_empty() && Root::nested(&dir)? {
                continue;
            }
            for entry in Dir::new(dir)? {
                *budget = budget
                    .checked_sub(1)
                    .ok_or_else(|| io::Error::other("inotify scan budget exceeded"))?;
                let entry = entry?;
                let name = entry.file_name().to_bytes();
                if matches!(name, b"." | b".." | b".git") {
                    continue;
                }
                match entry.file_type() {
                    FileType::Directory => todo.push(path.join(OsStr::from_bytes(name))),
                    FileType::Unknown => {
                        return Err(io::Error::other("unknown directory entry type"));
                    }
                    _ => (),
                }
            }
        }
        Ok(())
    }

    pub fn pump(&mut self, feed: &mut Feed) -> io::Result<()> {
        let mut buf = [MaybeUninit::uninit(); 16384];
        let mut read = inotify::Reader::new(&self.fd, &mut buf);
        let mut changed = BTreeSet::new();
        loop {
            let event = match read.next() {
                Ok(event) => event,
                Err(Errno::AGAIN) => break,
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
                            feed.hint(feed.now, &path);
                            if name.to_bytes() == b".git" && !dir.as_os_str().is_empty() {
                                changed.insert(dir.clone());
                            } else if flags.contains(Event::ISDIR)
                                && flags.intersects(
                                    Event::CREATE
                                        | Event::MOVED_FROM
                                        | Event::MOVED_TO
                                        | Event::DELETE,
                                )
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
        Ok(())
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
        let mut budget = 65536;
        for path in changed {
            if !feed.spec.includes(&path) && descend(&feed.spec, &path) {
                feed.request_reconcile(); // extra inputs may have appeared here
            }
            self.add_tree(path, &feed.spec, &mut budget)?;
        }
        Ok(())
    }
}

fn descend(spec: &WatchSpec, path: &Path) -> bool {
    !path.iter().any(|part| part == ".git")
        && (spec.includes(path)
            || spec
                .extra_files
                .range(path.to_owned()..)
                .next()
                .is_some_and(|p| p.starts_with(path)))
}
