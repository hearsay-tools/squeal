//! One nonblocking read per step. No reader thread or userspace event queue.
use super::{Feed, Loss, MAX_PATH, Rules, came::local, mounts::Mounts, native::Root};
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
    /// A folder is on a disk that others can write to.
    shared: bool,
    /// The links that lead there.
    links: BTreeSet<PathBuf>,
    /// Those of `behind` that could not be opened, so nothing tells of them.
    closed: BTreeSet<PathBuf>,
    /// Folders of the tree that this user may not open (032-1321). Nothing in
    /// there is an input, and the folder above tells when that changes.
    shut: BTreeSet<PathBuf>,
    /// Where those of `behind` really are.
    outside: BTreeSet<PathBuf>,
    /// Since before the first folder got its watch.
    mounts: Mounts,
    /// Each folder of the tree, and since when no name could come into it unseen
    /// (032-1013). `fresh` ones have a watch and no moment yet.
    since: BTreeMap<PathBuf, u64>,
    fresh: Vec<PathBuf>,
    /// Folders of `names` that the rules leave out. Only what comes there counts,
    /// and it is no news.
    noted: BTreeSet<PathBuf>,
}

/// A user may have 8,192 watches in all.
const NOTED: usize = 256;

impl Native {
    /// Readable while the kernel has events for `pump`.
    pub fn input(&self) -> Option<BorrowedFd<'_>> {
        Some(self.fd.as_fd())
    }

    pub fn new(path: &Path, spec: &Rules) -> io::Result<Self> {
        let mut native = Self {
            mounts: Mounts::now(),
            root: Root::open(path)?,
            path: path.to_owned(),
            fd: init(CreateFlags::CLOEXEC | CreateFlags::NONBLOCK)?,
            names: BTreeMap::new(),
            behind: BTreeSet::new(),
            refused: false,
            shared: false,
            links: BTreeSet::new(),
            closed: BTreeSet::new(),
            shut: BTreeSet::new(),
            outside: BTreeSet::new(),
            since: BTreeMap::new(),
            fresh: vec![],
            noted: BTreeSet::new(),
        };
        native.add_tree(PathBuf::new(), spec, &mut 2_000_000)?;
        Ok(native)
    }

    pub fn refused(&self) -> bool {
        self.refused
    }

    /// All that decides what is told, but for the moments.
    #[cfg(test)]
    pub fn told(&self) -> [BTreeSet<PathBuf>; 6] {
        let names = self.names.values().flatten().cloned().collect();
        let since = self.since.keys().cloned().collect();
        let [behind, closed] = [&self.behind, &self.closed].map(Clone::clone);
        [
            names,
            since,
            behind,
            closed,
            self.outside.clone(),
            self.noted.clone(),
        ]
    }

    /// The names whose watch is not on the folder that has the name now, and
    /// a `?` for each watch without a name.
    #[cfg(test)]
    pub fn astray(&self) -> Vec<PathBuf> {
        let names = self
            .names
            .iter()
            .flat_map(|(wd, of)| of.iter().map(|n| (*wd, n)));
        let there = |path: &PathBuf| match self.behind.contains(path) {
            true => Ok(std::fs::File::open(self.path.join(path))?.into()),
            false => self.root.directory(path).map(|dir| dir.fd),
        };
        let astray = names.filter(|(wd, path)| {
            let Ok(dir) = there(path) else { return true };
            let pinned = format!("/proc/self/fd/{}", dir.as_raw_fd());
            // The same folder has the same number, and keeps its events.
            let now = inotify::add_watch(&self.fd, pinned, Mask::MASK_ADD | Mask::MODIFY);
            now.map(|now| now as u32) != Ok(*wd)
        });
        let nameless = self.names.values().filter(|names| names.is_empty());
        let astray = astray.map(|(_, path)| path.clone());
        astray.chain(nameless.map(|_| "?".into())).collect()
    }

    /// Every change of what the rules name brings an event. A folder that was
    /// missing behind a link to packages has none when it comes.
    pub fn tells_all(&self) -> bool {
        let missing = |dir: &PathBuf| {
            let there = std::fs::metadata(self.path.join(dir));
            use io::ErrorKind::{NotADirectory, NotFound};
            there.is_err_and(|e| matches!(e.kind(), NotFound | NotADirectory))
        };
        !self.refused
            && !self.shared
            && self.closed.iter().all(missing)
            // An edit of a file that is mounted here is told where it is from.
            && self.mounts.none(|at| self.watches(at) && !at.is_dir())
    }

    fn watches(&self, at: &Path) -> bool {
        at.starts_with(&self.path) || self.outside.iter().any(|dir| at.starts_with(dir))
    }

    /// Since the last call something was mounted over a folder that is watched,
    /// in one or above one, or taken away there.
    pub fn remounted(&mut self) -> bool {
        let before = std::mem::replace(&mut self.mounts, Mounts::now());
        before.moved(&self.mounts, |at| {
            let mut dirs = self.outside.iter().chain([&self.path]);
            self.watches(at) || dirs.any(|dir| dir.starts_with(at))
        })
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
        self.shared |= !local(file);
        let names = self
            .names
            .entry(u32::try_from(wd).map_err(io::Error::other)?)
            .or_default();
        if !names.iter().any(|name| name == path) {
            names.push(path.to_owned());
        }
        Ok(())
    }

    /// Watch a folder that the rules leave out, for the names that come. No
    /// watch left, or a disk that others write to: then it stays unknown (false).
    pub fn note(&mut self, path: &Path, dir: &OwnedFd) -> bool {
        let known = self.noted.contains(path);
        if self.refused || (!known && self.noted.len() == NOTED) || !local(dir) {
            return false;
        }
        // The same folder keeps what it is watched for already.
        let mask = Mask::ONLYDIR
            | Mask::MASK_ADD
            | Mask::CREATE
            | Mask::MOVED_TO
            | Mask::DELETE_SELF
            | Mask::MOVE_SELF;
        let pinned = format!("/proc/self/fd/{}", dir.as_raw_fd());
        let Ok(wd) = add_watch(&self.fd, pinned, mask) else {
            return false;
        };
        let names = self.names.entry(wd as u32).or_default();
        if !names.iter().any(|name| name == path) {
            // Another folder than the one before, whose end is still to be told.
            names.push(path.to_owned());
            self.since.remove(path);
            self.fresh.push(path.to_owned());
            self.noted.insert(path.to_owned());
        }
        true
    }

    /// Beside the old one, before its last events are read: the folders that
    /// only it knows, also one that git ignores since something is in it.
    pub fn note_all(&mut self, old: &Self) {
        let mine: BTreeSet<_> = self.fresh.iter().cloned().collect();
        for path in old.since.keys().filter(|p| !mine.contains(*p)) {
            // What is below such a folder can be a whole build.
            if path.parent().is_some_and(|dir| mine.contains(dir))
                && let Ok(dir) = self.root.directory(path)
                && !dir.above
                && !dir.nested
            {
                self.note(path, &dir.fd);
            }
        }
    }

    /// The folders that got a watch are known from this moment on.
    pub fn stamp(&mut self, at: u64) {
        let fresh = self.fresh.drain(..);
        self.since.extend(fresh.map(|path| (path, at)));
    }

    /// Both watched at once, and the old one has told all: no gap between them.
    pub fn follow(&mut self, old: &Self) {
        for (path, at) in &mut self.since {
            if let Some(before) = old.since.get(path) {
                *at = *before;
            }
        }
    }

    /// The rules have `more` exact inputs than before. Each folder on the way to
    /// one gets a watch, as in a new tree: what is above the first one without a
    /// watch is as it was, and what comes there is followed by its event. False:
    /// a new tree costs less, or the system refuses one of them.
    pub fn add(&mut self, more: &[PathBuf], spec: &Rules, at: u64) -> io::Result<bool> {
        if more.len() > self.since.len() {
            return Ok(false);
        }
        let mut starts = BTreeSet::new();
        for path in more {
            let mut way: Vec<_> = path.ancestors().collect();
            way.pop();
            let watched = |p: &Path| self.since.contains_key(p) && !self.noted.contains(p);
            let Some(first) = way.into_iter().rev().find(|p| !watched(p)) else {
                continue;
            };
            // Not a file, nor a link that is only named itself.
            let follow = match self.root.kind(first)? {
                Some(FileType::Directory) => true,
                Some(FileType::Symlink) => spec.extra_below(first),
                _ => false,
            };
            if follow {
                starts.insert(first.to_owned());
            }
        }
        // Who only gets more events from the watch that it has knew all names.
        let noted = self
            .names
            .iter()
            .flat_map(|(wd, names)| names.iter().map(|n| (n, *wd)));
        let noted: Vec<_> = (noted.filter(|(name, _)| self.noted.contains(*name)))
            .filter_map(|(name, wd)| Some((name.clone(), wd, *self.since.get(name)?)))
            .collect();
        let mut budget = 2_000_000;
        let mut starts = starts.into_iter();
        let done = starts.try_for_each(|start| self.add_tree(start, spec, &mut budget));
        let done = done.and_then(|()| self.follow_links(spec));
        // Also after an error: a later moment would hide that one of them went.
        self.stamp(at);
        for (name, wd, before) in noted {
            let same = |(id, names): (&u32, &Vec<PathBuf>)| *id == wd || !names.contains(&name);
            if self.noted.contains(&name) {
                // The way to it can lead to another folder now.
                let there = match self.root.directory(&name) {
                    Ok(dir) => !dir.above && !dir.nested && self.note(&name, &dir.fd),
                    Err(_) => false,
                };
                if !there {
                    self.since.remove(&name);
                }
            } else if self.names.iter().all(same) {
                self.since.insert(name, before);
            }
        }
        self.stamp(at);
        done.map(|()| !self.refused)
    }

    /// The folders of the tree that are watched, each after the one it is in. A
    /// name in one of `noted` is no news to anybody.
    pub fn standing(&self) -> Vec<&Path> {
        let all = self.since.keys().filter(|p| !p.as_os_str().is_empty());
        let all = all.filter(|p| !self.noted.contains(*p));
        all.map(PathBuf::as_path).collect()
    }

    /// Since when this folder, and each one above it, has been watched here.
    pub fn since(&self, dir: &Path) -> Option<u64> {
        let above = dir.ancestors().map(|d| self.since.get(d).copied());
        above.collect::<Option<Vec<_>>>()?.into_iter().max()
    }

    pub fn link(&mut self, path: &Path, file: OwnedFd) -> io::Result<()> {
        self.register(path, &file, Mask::empty())
    }

    /// Nobody tells if another folder is behind a link now, or one in place of a
    /// file. So all of them are opened again, as for a new tree.
    fn follow_links(&mut self, spec: &Rules) -> io::Result<()> {
        let before = std::mem::take(&mut self.behind);
        self.outside.clear();
        for names in self.names.values_mut() {
            names.retain(|name| !before.contains(name));
        }
        let links = self.links.clone();
        let done = links
            .iter()
            .try_for_each(|link| self.add_behind(link, spec));
        self.drop_nameless().and(done)
    }

    /// `dir` is, or is behind, a link to packages. Watch the folder of each
    /// exact input there and nothing else: another worktree may use them too.
    fn add_behind(&mut self, dir: &Path, spec: &Rules) -> io::Result<()> {
        self.links.insert(dir.to_owned());
        let dirs: BTreeSet<_> = spec.packages(dir).filter_map(Path::parent).collect();
        for dir in dirs {
            // Missing or closed: the periodic pass still compares the install.
            let Ok(file) = std::fs::File::open(self.path.join(dir)) else {
                self.closed.insert(dir.to_owned());
                continue;
            };
            self.closed.remove(dir);
            if file.metadata()?.is_dir() {
                let mask = Mask::ONLYDIR | Mask::CREATE | Mask::DELETE | Mask::MOVE;
                let there = std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))?;
                self.outside.insert(there);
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
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                    self.shut.insert(path);
                    continue;
                }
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
            if !self.refused {
                self.noted.remove(&path);
                self.since.remove(&path);
                self.fresh.push(path.clone());
            }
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
                if flags.intersects(Event::IGNORED | Event::DELETE_SELF | Event::MOVE_SELF) {
                    for path in self.names.get(&id).into_iter().flatten() {
                        self.since.remove(path);
                    }
                }
                if flags.contains(Event::IGNORED) {
                    self.names.remove(&id);
                } else if let Some(paths) = self.names.get(&id) {
                    for dir in paths {
                        if let Some(name) = event.file_name() {
                            let path = dir.join(OsStr::from_bytes(name.to_bytes()));
                            if flags.intersects(Event::CREATE | Event::MOVED_TO) {
                                feed.came.add(&path);
                            }
                            if self.noted.contains(dir) {
                                continue;
                            }
                            if flags.intersects(MOVED) {
                                feed.moved_in(dir);
                            }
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
                            if flags.intersects(MOVED) && feed.spec.listed(dir) {
                                feed.hint(feed.now, dir);
                            }
                            if name.to_bytes() == b".git" && !dir.as_os_str().is_empty() {
                                changed.insert(dir.clone());
                            } else if (flags.contains(Event::ISDIR) || above)
                                && flags.intersects(MOVED)
                                || self.shut.contains(&path)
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
            self.stamp(feed.came.tick());
        }
        Ok(more)
    }

    fn drop_nameless(&mut self) -> io::Result<()> {
        for (wd, _) in self.names.extract_if(.., |_, names| names.is_empty()) {
            match inotify::remove_watch(&self.fd, wd as i32) {
                Ok(()) | Err(Errno::INVAL) => (), // already removed by the kernel
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }

    fn refresh(&mut self, changed: BTreeSet<PathBuf>, feed: &mut Feed) -> io::Result<()> {
        // Remove moved-out watches (including their children) before following
        // the current tree. Rename cookies may span reads or lack a peer.
        let stays = |p: &PathBuf| !p.ancestors().any(|a| changed.contains(a));
        self.names
            .values_mut()
            .for_each(|names| names.retain(stays));
        self.drop_nameless()?;
        self.behind.retain(stays);
        self.links.retain(stays);
        self.closed.retain(stays);
        self.shut.retain(stays);
        self.noted.retain(stays);
        self.since.retain(|p, _| stays(p));
        let mut budget = 65536;
        for path in changed {
            self.add_tree(path, &feed.spec, &mut budget)?;
        }
        Ok(())
    }
}
