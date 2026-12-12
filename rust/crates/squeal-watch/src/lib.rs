//! Root-relative hints only. The caller resolves membership and acknowledges a
//! failed observation by requesting another full pass. Times are monotonic ms.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

const MAX_HINTS: usize = 4096;
const MAX_PATH: usize = 4096;
const RECONCILE: u64 = 30_000;

#[derive(Default, Debug, PartialEq, Eq)]
pub struct WatchSpec {
    pub excluded: BTreeSet<PathBuf>,
    pub extra_files: BTreeSet<PathBuf>,
    /// Per-file watches for aliases of hard-linked files, with observed inode.
    pub hard_links: BTreeMap<PathBuf, u64>,
}

impl WatchSpec {
    fn includes(&self, path: &Path) -> bool {
        !path.iter().any(|name| name == ".git")
            && (self.extra_files.contains(path)
                || !path.ancestors().any(|p| self.excluded.contains(p)))
    }
}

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

#[derive(Debug)]
pub enum Loss {
    Capacity,
    InvalidPath,
    Dropped,
    Watch(std::io::Error),
}

/// The engine-facing debounce state, independent of OS delivery.
pub struct Feed {
    spec: WatchSpec,
    now: u64,
    pending: BTreeSet<PathBuf>,
    quiet: u64,
    limit: u64,
    full: u64,
    lost: Option<Loss>,
    // None: re-hinted, awaiting candidate processing. Keep the original deadline
    // through repeated writes and full passes, including while a retry is due.
    temps: BTreeMap<PathBuf, Option<u64>>,
}

impl Feed {
    pub fn new(now: u64, spec: WatchSpec) -> Self {
        Self {
            now,
            spec,
            full: now,
            quiet: u64::MAX,
            limit: u64::MAX,
            pending: BTreeSet::new(),
            temps: BTreeMap::new(),
            lost: None,
        }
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
            self.request_reconcile();
        }
        if !self.spec.includes(path) {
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

    pub fn report_loss(&mut self, reason: Loss) {
        self.lost.get_or_insert(reason);
        self.request_reconcile();
    }

    pub fn request_reconcile(&mut self) {
        self.full = self.now;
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
                self.report_loss(Loss::Capacity);
                return false;
            }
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
mod native;
pub use native::Watch;
