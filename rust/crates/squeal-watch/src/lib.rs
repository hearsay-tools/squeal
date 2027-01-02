//! Root-relative hints only. The caller resolves membership and acknowledges a
//! failed observation by requesting another full pass. Times are monotonic ms.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

const MAX_HINTS: usize = 4096;
const MAX_PATH: usize = 4096;
/// Between two regular full passes.
pub const RECONCILE: u64 = 30_000;

mod came;
mod rules;
use rules::Rules;
pub use rules::WatchSpec;

fn relative(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path.as_os_str().len() <= MAX_PATH
        && path.components().all(|c| matches!(c, Component::Normal(_)))
}

#[derive(Debug)]
pub struct Batch {
    pub paths: Vec<PathBuf>,
    /// A full observation, not just expansion of the hinted paths, is required.
    pub reconcile: bool,
    /// First reason since the last drain. A loss always requests reconciliation.
    pub lost: Option<Loss>,
}
impl Batch {
    /// Both in one, `newer` last.
    pub fn and(mut self, newer: Self) -> Self {
        self.paths.extend(newer.paths);
        self.paths.sort();
        self.paths.dedup();
        Self {
            paths: self.paths,
            reconcile: self.reconcile || newer.reconcile,
            lost: newer.lost.or(self.lost),
        }
    }
}

#[derive(Debug)]
pub enum Loss {
    Capacity,
    InvalidPath,
    Dropped,
    Watch(std::io::Error),
}

/// Which entries of the root itself came or went, also those that no rule lets
/// into a batch. An entry that only got other contents is not among them.
#[derive(Debug, Default)]
pub struct Entries {
    pub names: BTreeMap<PathBuf, Kinds>,
    /// There may have been more.
    pub lost: bool,
    /// Not all events were read. If one is about the root, its times tell.
    pub more: bool,
}

impl Entries {
    fn enter(&mut self, name: PathBuf, kinds: Kinds) {
        if self.names.len() == MAX_HINTS && !self.names.contains_key(&name) {
            self.lost = true;
            return;
        }
        let known = self.names.entry(name).or_default();
        known.file |= kinds.file;
        known.folder |= kinds.folder;
    }
    fn add(&mut self, old: Self) {
        self.lost |= old.lost;
        self.more |= old.more;
        for (name, kinds) in old.names {
            self.enter(name, kinds);
        }
    }
}

/// What came or went under one name.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Kinds {
    pub file: bool,
    pub folder: bool,
}

/// The engine-facing debounce state, independent of OS delivery.
pub struct Feed {
    spec: Rules,
    now: u64,
    pending: BTreeSet<PathBuf>,
    quiet: u64,
    limit: u64,
    full: u64,
    /// Something else than the time wants the next full pass.
    asked: bool,
    /// A finished run wants it.
    after_run: bool,
    /// Nothing but the time brought the last batch.
    regular: bool,
    /// Nothing but a finished run did.
    for_run: bool,
    lost: Option<Loss>,
    // None: re-hinted, awaiting candidate processing. Keep the original deadline
    // through repeated writes and full passes, including while a retry is due.
    temps: BTreeMap<PathBuf, Option<u64>>,
    temp_overflow: bool,
    entries: Entries,
    /// Something came that can change what git lists, and no batch names it.
    unnamed: bool,
    came: came::Came,
    /// While somebody asks which folders stand.
    moved: Option<standing::Moved>,
}

impl Feed {
    pub fn new(now: u64, spec: WatchSpec) -> std::io::Result<Self> {
        let spec = Rules::new(spec)?;
        Ok(Self {
            now,
            spec,
            full: now,
            asked: true,
            after_run: false,
            regular: false,
            for_run: false,
            quiet: u64::MAX,
            limit: u64::MAX,
            pending: BTreeSet::new(),
            temps: BTreeMap::new(),
            temp_overflow: false,
            entries: Entries::default(),
            unnamed: false,
            came: came::Came::default(),
            lost: None,
            moved: None,
        })
    }

    pub fn hint(&mut self, now: u64, path: &Path) {
        self.now = self.now.max(now);
        if !relative(path) {
            self.report_loss(Loss::InvalidPath);
            return;
        }
        if path
            .file_name()
            .is_some_and(|p| p == ".git" || p == ".gitignore")
        {
            self.unnamed = true;
            self.request_reconcile();
        }
        if !self.spec.includes(path) {
            // An ignored folder can come back as a file that git lists.
            self.unnamed |= self.spec.excludes(path);
            if self.spec.extra_below(path) {
                self.request_reconcile();
            }
            return;
        }
        if self.pending.is_empty() {
            self.limit = self.now.saturating_add(500);
        }
        self.quiet = self.now.saturating_add(100);
        if !self.pending.contains(path) {
            if self.pending.len() == MAX_HINTS {
                self.report_loss(Loss::Capacity);
                return;
            }
            self.pending.insert(path.to_owned());
        }
    }

    /// An entry of the root itself came or went.
    pub fn entered(&mut self, name: &Path, folder: bool) {
        let file = !folder;
        self.entries.enter(name.to_owned(), Kinds { file, folder });
    }

    /// A read brings at most 512 events, and `drain` still needs room for its
    /// own reads until the next batch goes out.
    fn has_room(&self) -> bool {
        self.pending.len() < MAX_HINTS / 8
    }

    /// The next read could bring more than the batch holds, which is a loss and
    /// costs a look at everything. So what is there goes out at once (032-1394).
    fn hurry(&mut self) {
        if self.pending.len() > MAX_HINTS / 4 * 3 {
            self.limit = self.now;
        }
    }

    pub fn report_loss(&mut self, reason: Loss) {
        self.entries.lost = true;
        self.came.lose();
        self.moved_unseen(&reason);
        self.lost.get_or_insert(reason);
        self.request_reconcile();
    }

    pub fn request_reconcile(&mut self) {
        self.full = self.now;
        self.asked = true;
    }

    /// A full pass now, for a run that ended.
    pub fn look_after_run(&mut self) {
        self.full = self.now;
        self.after_run = true;
    }

    pub fn next_wake(&self) -> u64 {
        let debounce = self.limit.min(self.quiet);
        self.temps
            .values()
            .flatten()
            .copied()
            .min()
            .unwrap_or(u64::MAX)
            .min(debounce)
            .min(self.full)
    }

    pub fn drain(&mut self, now: u64) -> Option<Batch> {
        self.now = self.now.max(now);
        if self.now < self.next_wake() {
            return None;
        }
        let reconcile = self.now >= self.full;
        let mut paths = if reconcile || self.now >= self.limit.min(self.quiet) {
            self.limit = u64::MAX;
            self.quiet = u64::MAX;
            std::mem::take(&mut self.pending)
        } else {
            BTreeSet::new()
        };
        // Unconsumed releases (ignored or gone before listing) must not keep
        // slots forever or waive a later save's hold under the same name.
        self.temps.retain(|_, deadline| deadline.is_some());
        for (path, deadline) in &mut self.temps {
            if deadline.is_some_and(|t| t <= self.now) {
                paths.insert(path.clone());
                *deadline = None;
            }
        }
        let asked = reconcile && std::mem::take(&mut self.asked);
        let after_run = reconcile && std::mem::take(&mut self.after_run);
        let alone = reconcile && !asked && paths.is_empty() && self.lost.is_none();
        self.regular = alone && !after_run;
        self.for_run = alone && after_run;
        if reconcile {
            self.full = self.now.saturating_add(RECONCILE);
        }
        Some(Batch {
            paths: paths.into_iter().collect(),
            reconcile,
            lost: self.lost.take(),
        })
    }

    /// Apply to candidates from hints *and* full passes. A vanished temp cancels
    /// the hold; a surviving temp gets one recheck after five seconds.
    pub fn hold_temp(&mut self, now: u64, path: &Path, exists: bool, tracked: bool) -> bool {
        self.now = self.now.max(now);
        if !atomic_temp(path) {
            return false;
        }
        if !exists || tracked || self.temps.get(path) == Some(&None) {
            self.temps.remove(path);
            return false;
        }
        if !self.temps.contains_key(path) {
            if self.temps.len() == MAX_HINTS || !relative(path) {
                // The recovery pass can encounter the very same excess temp.
                // Admit it normally and signal once until we have space again.
                if !self.temp_overflow {
                    self.report_loss(Loss::Capacity);
                    self.temp_overflow = true;
                }
                return false;
            }
            self.temp_overflow = false;
            self.temps
                .insert(path.to_owned(), Some(self.now.saturating_add(5000)));
        }
        true
    }
}

fn atomic_temp(path: &Path) -> bool {
    let mut parts = path
        .as_os_str()
        .as_encoded_bytes()
        .rsplitn(4, |&b| b == b'.');
    parts
        .next()
        .is_some_and(|s| !s.is_empty() && s.iter().all(u8::is_ascii_alphanumeric))
        && parts
            .next()
            .is_some_and(|s| !s.is_empty() && s.iter().all(u8::is_ascii_digit))
        && parts.next().is_some_and(|s| s.eq_ignore_ascii_case(b"tmp"))
        && parts.next().is_some()
}

#[cfg(target_os = "linux")]
#[path = "inotify.rs"]
mod backend;
#[cfg(target_os = "macos")]
#[path = "fsevents.rs"]
mod backend;
#[cfg(all(test, target_os = "linux"))]
mod limits;
#[cfg(target_os = "linux")]
mod mounts;
mod native;
#[cfg(target_os = "linux")]
mod watched;
pub use native::{Limit, Watch};
mod standing;
pub use standing::Standing;
#[cfg(all(test, target_os = "linux"))]
mod more;
