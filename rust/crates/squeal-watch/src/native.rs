use super::{Batch, Feed, Loss, Rules, WatchSpec, backend::Native};
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;
use std::io;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

/// Reads of 16 KiB that one question may take. A test run that writes into an
/// ignored directory leaves some; the kernel holds 16,384 events by default.
#[cfg(target_os = "linux")]
const READS: usize = 64;
#[cfg(not(target_os = "linux"))]
const READS: usize = 1;

pub struct Watch {
    root: PathBuf,
    native: Option<Native>,
    feed: Feed,
    pump: u64,
    rearm: bool,
}

impl Watch {
    /// Register before the first full observation. No polling fallback on error.
    pub fn start(root: &Path, spec: WatchSpec, now: u64) -> io::Result<Self> {
        if !root.is_absolute() {
            return Err(io::Error::other("watch root must be absolute"));
        }
        let root = root.canonicalize()?;
        let feed = Feed::new(now, spec)?;
        let native = subscribe(&root, &feed.spec)?;
        Ok(Self {
            root,
            native: Some(native),
            feed,
            pump: now,
            rearm: false,
        })
    }

    /// A commit tree needs the initial and explicit full passes (including
    /// completion fences), but has no edit stream or periodic scan.
    pub fn commit(root: &Path, spec: WatchSpec, now: u64) -> io::Result<Self> {
        Ok(Self {
            root: root.canonicalize()?,
            native: None,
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

    /// Register the replacement first. On error the old subscription is still live.
    pub fn update(&mut self, spec: WatchSpec) -> io::Result<()> {
        let spec = Rules::new(spec).inspect_err(|_| self.request_reconcile())?;
        if self.rearm || self.feed.spec != spec {
            self.request_reconcile();
            if self.native.is_some() {
                self.native = Some(subscribe(&self.root, &spec)?);
            }
            self.rearm = false;
            self.feed.pending.clear();
            self.feed.temps.retain(|p, _| spec.includes(p));
            self.feed.spec = spec;
        }
        Ok(())
    }

    /// Check the native queue at least every 25ms, not the contents of the tree.
    pub fn next_wake(&self) -> u64 {
        self.pump.min(self.feed.next_wake())
    }

    pub fn drain(&mut self, now: u64) -> Option<Batch> {
        self.feed.now = self.feed.now.max(now);
        let Some(native) = &mut self.native else {
            let batch = self.feed.drain(now)?;
            self.feed.full = u64::MAX;
            return Some(batch);
        };
        self.pump = self.feed.now.saturating_add(25);
        if let Err(e) = native.pump(&mut self.feed) {
            self.feed.report_loss(Loss::Watch(e));
        }
        let mut batch = self.feed.drain(now)?;
        // A marker may appear after we queued the hint. Check once per unique
        // path, at delivery, including hard links and released temps.
        batch.paths.retain(|path| {
            let parent = path.parent().unwrap();
            if parent.as_os_str().is_empty() {
                return true;
            }
            match native.root.directory(parent, false) {
                Ok(dir) => dir.is_some(),
                Err(e) if e.kind() == io::ErrorKind::NotFound => true,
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

    /// Whether anything in the watched files can have moved since the last
    /// drain. Reads the native queue to its end, as names that the rules
    /// exclude can stand before an edit. True when that is not known: without
    /// a native watch, for a queue that keeps filling, and on macOS, whose
    /// events arrive some time after the edit.
    pub fn stirred(&mut self) -> bool {
        let Some(native) = &mut self.native else {
            return true;
        };
        let mut empty = false;
        for _ in 0..READS {
            match native.pump(&mut self.feed) {
                Ok(false) => (),
                Ok(true) => {
                    empty = true;
                    break;
                }
                Err(e) => {
                    self.feed.report_loss(Loss::Watch(e));
                    break;
                }
            }
        }
        !empty
            || self.rearm
            || self.feed.lost.is_some()
            || !self.feed.pending.is_empty()
            || self.feed.temps.values().any(Option::is_some)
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
        let file = native.root.file(path, inode).map_err(|e| {
            io::Error::new(e.kind(), format!("watch hard link {}: {e}", path.display()))
        })?;
        native.link(path, file)?;
    }
    Ok(native)
}

// Pin each component before opening the next. Neither descent nor registering
// a hard link can be redirected by replacing an ancestor with a symlink.
pub(super) struct Root(OwnedFd);
const DIRECTORY: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

impl Root {
    pub fn open(path: &Path) -> io::Result<Self> {
        Ok(Self(fs::open(path, DIRECTORY, Mode::empty())?))
    }

    // None means an opaque nested checkout, including a gitfile or dangling link.
    pub fn directory(&self, path: &Path, allow_nested_leaf: bool) -> io::Result<Option<OwnedFd>> {
        let mut dir = fs::openat(&self.0, ".", DIRECTORY, Mode::empty())?;
        let mut parts = path.iter().peekable();
        while let Some(part) = parts.next() {
            dir = fs::openat(&dir, part, DIRECTORY, Mode::empty())?;
            if (!allow_nested_leaf || parts.peek().is_some()) && Self::nested(&dir)? {
                return Ok(None);
            }
        }
        Ok(Some(dir))
    }

    pub fn nested(dir: &OwnedFd) -> io::Result<bool> {
        match fs::statat(dir, ".git", AtFlags::SYMLINK_NOFOLLOW) {
            Ok(_) => Ok(true),
            Err(Errno::NOENT) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    fn file(&self, path: &Path, inode: u64) -> io::Result<OwnedFd> {
        let parent = self
            .directory(path.parent().unwrap(), false)?
            .ok_or_else(|| io::Error::other("nested checkout"))?;
        #[cfg(target_os = "linux")]
        let flags = OFlags::PATH;
        #[cfg(target_os = "macos")]
        let flags = OFlags::RDONLY;
        let file = fs::openat(
            &parent,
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
