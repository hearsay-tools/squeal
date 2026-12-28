use super::{
    Batch, Entries, Feed, Loss, RECONCILE, Rules, WatchSpec, backend::Native, came::local,
};
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;
use std::collections::{HashMap, HashSet};
use std::io;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::path::{Path, PathBuf};

/// What the system has no more of for this user or process (032-916).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// Inotify instances or open files (EMFILE, ENFILE): nothing is watched.
    Watchers,
    /// Inotify watches (ENOSPC): a part of the tree is watched.
    Folders,
}

impl Limit {
    fn of(next: &io::Result<Native>) -> Option<Self> {
        match next {
            Ok(native) => native.refused().then_some(Self::Folders),
            Err(e) => match Errno::from_io_error(e)? {
                Errno::MFILE | Errno::NFILE => Some(Self::Watchers),
                _ => None,
            },
        }
    }
}

/// The longest pause between two tries for what the system refused.
const RETRY: u64 = 8 * RECONCILE;

pub struct Watch {
    root: PathBuf,
    /// None: a commit tree, or no watcher since `limit`.
    native: Option<Native>,
    /// Until this ends, the full passes find what no watch tells.
    limit: Option<Limit>,
    /// The next try, and the pause after it.
    again: u64,
    pause: u64,
    feed: Feed,
    pump: u64,
    rearm: bool,
}

impl Watch {
    /// Register before the first full observation. At a limit of the system the
    /// full passes go on alone (032-916). Any other error ends the start.
    pub fn start(root: &Path, spec: WatchSpec, now: u64) -> io::Result<Self> {
        if !root.is_absolute() {
            return Err(io::Error::other("watch root must be absolute"));
        }
        let root = root.canonicalize()?;
        let feed = Feed::new(now, spec)?;
        let mut watch = Self {
            root,
            native: None,
            limit: None,
            again: 0,
            pause: RECONCILE,
            feed,
            pump: now,
            rearm: false,
        };
        watch.attach()?;
        Ok(watch)
    }

    /// A commit tree needs the initial and explicit full passes (including
    /// completion fences), but has no edit stream or periodic scan.
    pub fn commit(root: &Path, spec: WatchSpec, now: u64) -> io::Result<Self> {
        Ok(Self {
            root: root.canonicalize()?,
            native: None,
            limit: None,
            again: 0,
            pause: RECONCILE,
            feed: Feed::new(now, spec)?,
            pump: u64::MAX,
            rearm: false,
        })
    }

    /// Backend loss still requires an update, even with identical rules.
    /// A failed replacement does not clear this flag.
    pub fn needs_rearm(&self) -> bool {
        self.rearm
    }

    /// What the system refuses now. The answers stay right, but an edit that
    /// nobody names is found by a full pass only.
    pub fn limit(&self) -> Option<Limit> {
        self.limit
    }

    /// Nothing is watched: there is no [`Self::input`] to wait for, and only
    /// [`Self::due`] brings something.
    pub fn blind(&self) -> bool {
        self.limit.is_some() && self.native.is_none()
    }

    /// Somebody may have changed a file that no watch tells about. Then the
    /// next full pass comes now, but at least a second after the last one.
    pub fn look_soon(&mut self) {
        if self.limit.is_some() {
            let soon = self.feed.full.saturating_sub(RECONCILE - 1_000);
            self.feed.full = self.feed.full.min(soon.max(self.feed.now));
        }
    }

    /// Register the replacement first. On error the old subscription is still live.
    pub fn update(&mut self, spec: WatchSpec) -> io::Result<()> {
        let spec = Rules::new(spec).inspect_err(|_| self.request_reconcile())?;
        if self.rearm || self.feed.spec != spec {
            self.request_reconcile();
            let old = std::mem::replace(&mut self.feed.spec, spec);
            if (self.native.is_some() || self.limit.is_some())
                && let Err(e) = self.attach()
            {
                self.feed.spec = old;
                return Err(e);
            }
            self.rearm = false;
            self.feed.pending.clear();
            let spec = &self.feed.spec;
            self.feed.temps.retain(|p, _| spec.includes(p));
        }
        Ok(())
    }

    /// Two subscriptions at once can be more than the system has left, and a
    /// part of the tree holds what the whole one needs. Then the old one goes
    /// first. A full pass must follow: nobody tells what changes in between.
    fn attach(&mut self) -> io::Result<()> {
        if self.limit.is_some() {
            self.native = None;
        }
        let mut next = subscribe(&self.root, &self.feed.spec);
        let mut limit = Limit::of(&next);
        if limit.is_some() && self.native.take().is_some() {
            drop(next);
            next = subscribe(&self.root, &self.feed.spec);
            // Another error now is for the next try to tell.
            limit = Limit::of(&next).or(limit.filter(|_| next.is_err()));
        }
        if limit.or(self.limit).is_some() {
            self.again = self.feed.now.saturating_add(self.pause);
            self.pause = (2 * self.pause).min(RETRY);
        }
        let mut gap = false;
        match next {
            Ok(mut native) => {
                gap = self.native.is_none();
                if let Some(old) = &self.native {
                    native.note_all(old);
                }
                // The old one may still hold what no batch tells.
                let more = self.pump();
                self.feed.entries.more |= more;
                native.stamp(self.feed.came.tick());
                match &self.native {
                    Some(old) if !more => native.follow(old),
                    _ => self.feed.came.lose(),
                }
                self.native = Some(native);
            }
            Err(e) if limit.is_none() => return Err(e),
            Err(_) => (),
        }
        self.limit = limit;
        if limit.is_none() {
            self.pause = RECONCILE;
            self.feed.entries.lost |= gap;
        }
        Ok(())
    }

    /// Check the native queue at least every 25ms, not the contents of the tree.
    pub fn next_wake(&self) -> u64 {
        self.pump.min(self.feed.next_wake())
    }

    /// Between two drains nothing can come but input on this descriptor and
    /// the moment `due` (032-591). None: only `next_wake` tells.
    pub fn input(&self) -> Option<BorrowedFd<'_>> {
        self.native.as_ref()?.input()
    }

    /// The next debounce, held temporary file or full pass.
    pub fn due(&self) -> u64 {
        self.feed.next_wake()
    }

    pub fn drain(&mut self, now: u64) -> Option<Batch> {
        self.drain_inner(now, false)
    }

    /// Include hints still debouncing in a look we already owe. Keep the
    /// deadlines of temporary files and the next full comparison intact.
    pub fn drain_retry(&mut self, now: u64) -> Option<Batch> {
        self.drain_inner(now, true)
    }

    fn drain_inner(&mut self, now: u64, retry: bool) -> Option<Batch> {
        self.feed.now = self.feed.now.max(now);
        // Before the look at everything, which finds what came until now.
        if self.limit.is_some() && self.feed.now >= self.feed.full.max(self.again) {
            let _ = self.attach(); // the pass itself reports a lost folder
        }
        let Some(native) = &mut self.native else {
            self.pump = u64::MAX;
            let mut batch = self.feed.drain(now)?;
            if self.limit.is_none() {
                self.feed.full = u64::MAX; // a commit tree
            } else if !batch.paths.is_empty() {
                // A temporary file that stayed. Only a pass knows its folders.
                batch.reconcile = true;
                batch.paths.clear();
            }
            return Some(batch);
        };
        self.pump = self.feed.now.saturating_add(25);
        if let Err(e) = native.pump(&mut self.feed) {
            self.feed.report_loss(Loss::Watch(e));
        }
        if native.refused() && self.limit.is_none() {
            self.limit = Some(Limit::Folders);
            self.again = self.feed.now.saturating_add(self.pause);
        }
        if retry && !self.feed.pending.is_empty() {
            self.feed.quiet = self.feed.now;
        }
        let mut batch = self.feed.drain(now)?;
        // A marker may appear after we queued the hint. Check once per unique
        // path, at delivery, including hard links and released temps.
        batch.paths.retain(|path| {
            let parent = path.parent().unwrap();
            if parent.as_os_str().is_empty() {
                return true;
            }
            let exact = || self.feed.spec.extra(path) || self.feed.spec.extra_below(path);
            match native.root.directory(parent) {
                Ok(dir) => !dir.above && !dir.nested || exact(),
                Err(e) if e.kind() == io::ErrorKind::NotFound => true,
                // An input behind a link to packages (032-603).
                Err(e) if e.kind() == io::ErrorKind::NotADirectory => self.feed.spec.extra(path),
                Err(e) => {
                    batch.lost.get_or_insert(Loss::Watch(e));
                    batch.reconcile = true;
                    false
                }
            }
        });
        // Lost topology changes can leave inotify watching the wrong tree.
        // Retry registration when the caller provides fresh rules after a pass.
        self.rearm |= matches!(batch.lost, Some(Loss::Dropped | Loss::Watch(_)));
        (batch.reconcile || !batch.paths.is_empty()).then_some(batch)
    }

    /// All that is there now, as long as the next batch has room for it: with
    /// too many paths it would become a look at everything. The kernel's queue
    /// holds 16,384 events or what the user has set. True: more may wait.
    fn pump(&mut self) -> bool {
        let Some(native) = &mut self.native else {
            return false;
        };
        for _ in 0..256 {
            if !self.feed.has_room() {
                break;
            }
            match native.pump(&mut self.feed) {
                Ok(true) => (),
                Ok(false) => return false,
                Err(e) => {
                    self.feed.report_loss(Loss::Watch(e));
                    return false;
                }
            }
        }
        true
    }

    /// Since the last call, up to now, whether or not a batch has them. At a
    /// limit of the system no name is told, since there may be others.
    pub fn entries(&mut self) -> Entries {
        let more = self.pump();
        let mut entries = std::mem::take(&mut self.feed.entries);
        entries.more |= more || entries.lost && entries.names.len() == super::MAX_HINTS;
        if self.limit.is_some() {
            entries.names.clear();
        }
        entries
    }

    /// Return the root events of an unfinished look to the same subscription.
    /// A replacement subscription always needs a full look instead.
    pub fn restore_entries(&mut self, taken: Entries) {
        self.feed.entries.more |= taken.more;
        self.feed.entries.lost |= taken.lost || self.limit.is_some();
        for (name, kinds) in taken.names {
            if kinds.file {
                self.feed.entered(&name, false);
            }
            if kinds.folder {
                self.feed.entered(&name, true);
            }
        }
        if self.feed.entries.lost {
            self.request_reconcile();
        }
    }

    /// What `entries` gave has been of no use.
    pub fn lose_entries(&mut self) {
        self.feed.entries.lost = true;
    }

    /// The rules leave `path` out, and somebody is about to read its names.
    /// From now on the names that come are known here too (032-1013).
    pub fn note(&mut self, path: &Path, dir: &OwnedFd) {
        if let Some(native) = &mut self.native {
            native.note(path, dir);
            native.stamp(self.feed.came.tick());
        }
    }

    /// For [`Self::never`]. Take it before the names of a folder are read.
    pub fn mark(&self) -> u64 {
        self.feed.came.mark()
    }

    /// No mark before this one is asked for any more.
    pub fn forget(&mut self, until: u64) {
        self.feed.came.forget(until);
    }

    /// Those that never came since their mark, up to now, not even for a moment.
    /// Each was missing at its mark, in a folder that was there. A folder that
    /// was not watched all the time, or stood elsewhere, says nothing, nor does
    /// a watch that lost events or has not read all of them.
    pub fn never(&mut self, names: impl Iterator<Item = (PathBuf, u64)>) -> HashSet<PathBuf> {
        let mut never = HashSet::new();
        if self.pump() || self.limit.is_some() {
            return never;
        }
        let Some(native) = &self.native else {
            return never;
        };
        let mut since = HashMap::new();
        for (name, mark) in names {
            let Some(dir) = name.parent() else { continue };
            let since = since.entry(dir.to_owned()).or_insert_with(|| {
                let there = native.root.directory(dir);
                let there = there.is_ok_and(|d| !d.above && !d.nested && local(&d.fd));
                native.since(dir).filter(|_| there)
            });
            if since.is_some_and(|since| since <= mark) && !self.feed.came.since(&name, mark) {
                never.insert(name);
            }
        }
        never
    }

    pub fn request_reconcile(&mut self) {
        self.feed.request_reconcile();
    }

    /// See [`Feed::hold_temp`].
    pub fn hold_temp(&mut self, now: u64, path: &Path, exists: bool, tracked: bool) -> bool {
        self.feed.hold_temp(now, path, exists, tracked)
    }
}

fn subscribe(root: &Path, spec: &Rules) -> io::Result<Native> {
    let mut native = Native::new(root, spec)?;
    for (path, inode) in spec.links() {
        let file = native
            .root
            .file(path, inode, spec.extra(path))
            .map_err(|e| {
                io::Error::new(e.kind(), format!("watch hard link {}: {e}", path.display()))
            })?;
        native.link(path, file)?;
    }
    Ok(native)
}

// Pin each component before opening the next. Neither descent nor registering
// a hard link can be redirected by replacing an ancestor with a symlink.
pub(super) struct Root(OwnedFd);

/// A folder below the root. Git describes nothing in a nested checkout, which
/// has a `.git` of any kind, so only exact inputs count there (032-767).
pub(super) struct Opened {
    pub fd: OwnedFd,
    /// A folder above it is a nested checkout.
    pub above: bool,
    pub nested: bool,
}
const DIRECTORY: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

impl Root {
    pub fn open(path: &Path) -> io::Result<Self> {
        Ok(Self(fs::open(path, DIRECTORY, Mode::empty())?))
    }

    pub fn directory(&self, path: &Path) -> io::Result<Opened> {
        let mut fd = fs::openat(&self.0, ".", DIRECTORY, Mode::empty())?;
        let (mut above, mut nested) = (false, false);
        for part in path {
            above |= nested;
            fd = fs::openat(&fd, part, DIRECTORY, Mode::empty())?;
            nested = Self::nested(&fd)?;
        }
        Ok(Opened { fd, above, nested })
    }

    fn nested(dir: &OwnedFd) -> io::Result<bool> {
        match fs::statat(dir, ".git", AtFlags::SYMLINK_NOFOLLOW) {
            Ok(_) => Ok(true),
            Err(Errno::NOENT) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    fn file(&self, path: &Path, inode: u64, exact: bool) -> io::Result<OwnedFd> {
        let parent = self.directory(path.parent().unwrap())?;
        if (parent.above || parent.nested) && !exact {
            return Err(io::Error::other("nested checkout"));
        }
        #[cfg(target_os = "linux")]
        let flags = OFlags::PATH;
        #[cfg(target_os = "macos")]
        let flags = OFlags::RDONLY;
        let file = fs::openat(
            &parent.fd,
            path.file_name().unwrap(),
            flags | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK,
            Mode::empty(),
        )?;
        let stat = fs::fstat(&file)?;
        if !FileType::from_raw_mode(stat.st_mode).is_file() || stat.st_ino != inode {
            return Err(io::Error::other("hard-link identity changed"));
        }
        Ok(file)
    }
}

#[cfg(test)]
mod retry {
    use super::*;

    #[test]
    fn retry_includes_an_edit_still_debouncing_without_a_full_pass() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut watch = Watch::start(tmp.path(), WatchSpec::default(), 0)?;
        watch.drain(0);
        watch.entries(); // initial subscription gap
        let taken = watch.entries();
        watch.feed.hint(1, Path::new("edited"));
        watch.restore_entries(taken);
        assert!(watch.drain(1).is_none());
        let batch = watch.drain_retry(1).unwrap();
        assert_eq!(batch.paths, [PathBuf::from("edited")]);
        assert!(!batch.reconcile && batch.lost.is_none());
        Ok(())
    }

    #[test]
    fn restoring_names_keeps_both_kinds_and_reports_the_bound() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut watch = Watch::commit(tmp.path(), WatchSpec::default(), 0)?;
        watch.drain(0);
        watch.feed.entered(Path::new("both"), false);
        watch.feed.entered(Path::new("another"), false);
        let taken = watch.entries();
        watch.feed.entered(Path::new("both"), true);
        for n in 1..crate::MAX_HINTS {
            watch.feed.entered(&PathBuf::from(n.to_string()), true);
        }
        watch.restore_entries(taken);
        let came = watch.entries();
        assert_eq!(came.names.len(), crate::MAX_HINTS);
        assert!(came.more && came.lost);
        let both = came.names[Path::new("both")];
        assert!(both.file && both.folder);
        assert!(watch.drain(1).unwrap().reconcile);
        Ok(())
    }

    #[test]
    fn a_real_loss_during_a_failed_look_still_needs_a_full_pass() -> io::Result<()> {
        for loss in [
            Some(Loss::Dropped),
            Some(Loss::Watch(io::Error::other("watch"))),
            None,
        ] {
            let tmp = tempfile::tempdir()?;
            let mut watch = Watch::start(tmp.path(), WatchSpec::default(), 0)?;
            watch.drain(0);
            watch.entries();
            watch.feed.entered(Path::new("file"), false);
            let taken = watch.entries();
            let limit = loss.is_none();
            if let Some(reason) = loss {
                watch.feed.report_loss(reason);
            } else {
                watch.limit = Some(Limit::Folders);
                watch.again = RECONCILE;
            }
            watch.restore_entries(taken);
            let batch = watch.drain(1).unwrap();
            assert!(batch.reconcile && watch.entries().lost);
            assert_eq!(batch.lost.is_some(), !limit);
            assert_eq!(watch.needs_rearm(), !limit);
            watch.update(WatchSpec::default())?;
            assert!(!watch.needs_rearm());
        }
        Ok(())
    }
}
