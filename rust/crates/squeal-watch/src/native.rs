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
    pub(super) root: PathBuf,
    /// None: a commit tree, or no watcher since `limit`.
    pub(super) native: Option<Native>,
    /// Until this ends, the full passes find what no watch tells.
    limit: Option<Limit>,
    /// The next try, and the pause after it.
    again: u64,
    pause: u64,
    pub(super) feed: Feed,
    pump: u64,
    rearm: bool,
    /// Other rules since the last full pass.
    anew: bool,
    /// The last batch has all that was told until then, by the rules of the
    /// full pass before it.
    told: bool,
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
            anew: false,
            told: false,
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
            anew: false,
            told: false,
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

    /// The last batch came only because it was time, and an event tells of each
    /// change here. So this full pass may wait (032-1220). It may not without
    /// a watch, at a limit of the system, after a loss, on a disk that others can
    /// write to, or where nobody says what is mounted. What is outside the tree
    /// is the caller's to ask.
    pub fn may_wait(&self) -> bool {
        self.feed.regular && !self.rearm && self.native.as_ref().is_some_and(Native::tells_all)
    }

    /// The last batch came only because a run had ended.
    pub fn is_for_run(&self) -> bool {
        self.feed.for_run
    }

    /// And there was no event until then, so this full pass would find only
    /// what no event tells of. As for [`Self::may_wait`].
    pub fn may_skip(&self) -> bool {
        let told = self.told && !self.rearm && self.is_for_run();
        told && self.native.as_ref().is_some_and(Native::tells_all)
    }

    /// An event tells of each change here, and the last batch had all of them
    /// (032-1220). See [`Self::may_wait`] for where that is not so. No event
    /// tells of a mount, so this looks what is mounted now: another folder is a
    /// loss, as at a full pass.
    pub fn told_all(&mut self) -> bool {
        if self.native.as_mut().is_some_and(Native::remounted) {
            self.feed.report_loss(Loss::Dropped);
        }
        !self.rearm
            && self.feed.pending.is_empty()
            && self.feed.lost.is_none()
            && self.native.as_ref().is_some_and(Native::tells_all)
    }

    /// Since the last call something came that can change what git lists, such
    /// as a repository in a folder, and no batch names it (032-1357).
    pub fn take_unnamed(&mut self) -> bool {
        std::mem::take(&mut self.feed.unnamed)
    }

    /// Nothing came since the last batch, up to now: what git listed for the
    /// look at that batch is what it would list again (032-1357). Without a
    /// watch that tells each change this is never so.
    pub fn is_quiet(&mut self) -> bool {
        let more = self.pump();
        !more && !self.feed.unnamed && self.told_all()
    }

    /// Somebody may have changed a file that no watch tells about. Then the
    /// next full pass comes now, but at least a second after the last one.
    pub fn look_soon(&mut self) {
        if self.limit.is_some() {
            let soon = self.feed.full.saturating_sub(RECONCILE - 1_000);
            self.feed.full = self.feed.full.min(soon.max(self.feed.now));
        }
    }

    /// The next regular full pass is due in `left` at the latest.
    pub fn look_within(&mut self, left: u64) {
        let latest = self.feed.now.saturating_add(left);
        self.feed.full = self.feed.full.min(latest);
    }

    /// Whether a file that comes at this path is told, as the rules are now. A
    /// lost watch says nothing before its replacement.
    pub fn covers(&self, path: &Path) -> bool {
        !self.rearm && self.feed.spec.includes(path)
    }

    /// Exact inputs that it covers, and that are not there. The folders that are
    /// have their watch, so only the rules name more: a boundary that comes
    /// above one of them later is then followed to it, as after an `update`.
    pub fn expect<'a>(&mut self, names: impl IntoIterator<Item = &'a Path>) -> io::Result<()> {
        names.into_iter().try_for_each(|p| self.feed.spec.expect(p))
    }

    /// The same for what git ignores or no longer ignores (032-1394). The live watch goes
    /// on telling, by these rules from its next event on. What is there and is left out no
    /// longer counts as one that came just now: git may name nothing in it yet. After an
    /// error only another subscription will do.
    pub fn exclude(&mut self, path: &Path, excluded: bool) -> io::Result<()> {
        self.feed.spec.exclude(path, excluded)?;
        if !excluded && self.root.join(path).symlink_metadata().is_ok() {
            if let Some(native) = &mut self.native {
                native.came(path, &mut self.feed)?;
            }
            self.feed.hint(self.feed.now, path);
        }
        Ok(())
    }

    /// Register the replacement first. On error the old subscription is still live.
    pub fn update(&mut self, spec: WatchSpec) -> io::Result<()> {
        let spec = Rules::new(spec).inspect_err(|_| self.request_reconcile())?;
        if self.rearm || self.feed.spec != spec {
            self.request_reconcile();
            self.anew = true;
            let old = std::mem::replace(&mut self.feed.spec, spec);
            let mut grown = true;
            if self.native.is_some() || self.limit.is_some() {
                grown = self.grow(&old);
                if !grown && let Err(e) = self.attach() {
                    self.feed.spec = old;
                    return Err(e);
                }
            }
            self.rearm = false;
            // The names that are dropped here are in no batch.
            self.feed.unnamed |= !grown || !self.feed.pending.is_empty();
            self.feed.pending.clear();
            let spec = &self.feed.spec;
            self.feed.temps.retain(|p, _| spec.includes(p));
        }
        Ok(())
    }

    /// The same for names that a run has read. The full pass that must follow
    /// is one for that run.
    pub fn update_for_run(&mut self, spec: WatchSpec) -> io::Result<()> {
        let asked = self.rearm || self.feed.asked;
        self.update(spec)?;
        if self.feed.asked && !asked {
            self.feed.asked = false;
            self.feed.look_after_run();
        }
        Ok(())
    }

    /// The rules differ from `old` by more exact inputs alone, and the live watch
    /// has them now (032-1312). It goes on telling, so nothing is missed, and the
    /// full pass that must follow reads the new folders after they got their
    /// watch. False: only another subscription will do.
    fn grow(&mut self, old: &Rules) -> bool {
        if self.rearm || self.limit.is_some() {
            return false;
        }
        let Some(more) = old.more(&self.feed.spec) else {
            return false;
        };
        let at = self.feed.came.tick();
        let Some(native) = &mut self.native else {
            return false;
        };
        // The watches stay on what a mount hides. Only this call tells of it, so
        // it stays a loss if the replacement fails.
        self.rearm = native.remounted();
        // An error is for the replacement to tell, if it finds one too.
        !self.rearm
            && native.root.is_at(&self.root)
            && native.add(&more, &self.feed.spec, at).unwrap_or(false)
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
        let more = native.pump(&mut self.feed).unwrap_or_else(|e| {
            self.feed.report_loss(Loss::Watch(e));
            true
        });
        // The folders below are others now, so this pass and new watches are due.
        if self.feed.now >= self.feed.full && native.remounted() {
            self.feed.report_loss(Loss::Dropped);
        }
        if native.refused() && self.limit.is_none() {
            self.limit = Some(Limit::Folders);
            self.again = self.feed.now.saturating_add(self.pause);
        }
        self.feed.hurry();
        let mut batch = self.feed.drain(now)?;
        self.told = !more && !self.anew;
        self.anew &= !batch.reconcile;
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
                // Or closed to this user, which is news for its readers.
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
                    ) =>
                {
                    true
                }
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
    pub(super) fn pump(&mut self) -> bool {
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
        entries.more |= more;
        if self.limit.is_some() {
            entries.names.clear();
        }
        entries
    }

    /// A look that failed gives back what `entries` gave it. The next call has that
    /// too, as if there had been no call between (032-1385).
    pub fn return_entries(&mut self, old: Entries) {
        self.feed.entries.add(old);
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

    /// See [`Feed::look_after_run`].
    pub fn look_after_run(&mut self) {
        self.feed.look_after_run();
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

    /// The path still leads to this folder. No event tells if one above it moved.
    pub fn is_at(&self, path: &Path) -> bool {
        let stats = fs::fstat(&self.0).and_then(|own| Ok((own, fs::lstat(path)?)));
        stats.is_ok_and(|(a, b)| (a.st_dev, a.st_ino) == (b.st_dev, b.st_ino))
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

    /// What has this name now. A link on the way to it ends the way.
    #[cfg(target_os = "linux")]
    pub fn kind(&self, path: &Path) -> io::Result<Option<FileType>> {
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return Ok(Some(FileType::Directory));
        };
        let gone = |e: &io::Error| {
            use io::ErrorKind::{NotADirectory, NotFound};
            matches!(e.kind(), NotFound | NotADirectory)
        };
        let dir = match self.directory(parent) {
            Err(e) if gone(&e) => return Ok(None),
            dir => dir?.fd,
        };
        match fs::statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(stat) => Ok(Some(FileType::from_raw_mode(stat.st_mode))),
            Err(Errno::NOENT) => Ok(None),
            Err(e) => Err(e.into()),
        }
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
