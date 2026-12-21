//! One CPU sample per clone (row 032-375): the clone's one tree and host
//! reading ([`CloneSource`], over 032-364's `CloneCpu` in [`ProcClone`])
//! split into a `TreeCpu` and a `HostCpu` per resolved pool, for the 032-363
//! driver's `Worktree`. Runs on the future host agent thread only. See
//! `cpu/NOTES.md` for the arithmetic, identity and limits.
//!
//! The tree is split once, by injected worker weights; the host's busy cores
//! are not split. Readers never do I/O: only [`CloneSplit::sample`] reads the
//! source, at most once per [`SAMPLE_GAP_MS`], and only when the agent calls
//! it. There is no timer here.

mod proc;
mod state;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};

use squeal_scheduler::capacity::host::{HOST_WINDOW_MIN_MS, HostCpu, MARK_FRESH_MS, TreeCpu};

use state::{Chain, Entry, HostReader, Shared, State, TreeReader, lock};

pub use proc::ProcClone;

/// Calls of [`CloneSplit::sample`] closer than this to the last sample reuse
/// it: half the pool's 1 s host re-read, so a pool's re-read always finds a
/// newer sample when the agent sampled before it.
pub const SAMPLE_GAP_MS: f64 = HOST_WINDOW_MIN_MS as f64 / 2.0;

/// A reader answers `None` while the latest sample is this old: a window that
/// ended this long ago is not a current reading (the policy's 30 s).
pub const SAMPLE_STALE_MS: f64 = MARK_FRESH_MS as f64;

/// The agent's monotonic clock in ms; only differences count. Never the wall
/// clock: marks and episodes use that, not this.
pub type Clock = Box<dyn FnMut() -> f64 + Send>;

/// One paired read of the clone's tree and the host.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// The tree's cores since the previous sample; `None` at the first, after
    /// a failed read, or when not readable now.
    pub tree: Option<f64>,
    /// When the tree's window ended, on the source's monotonic clock (ms).
    pub tree_at: f64,
    /// The host's busy cores since the previous sample; `None` as `tree`.
    pub host: Option<f64>,
    /// When the host's window ended, on the source's monotonic clock (ms).
    pub host_at: f64,
}

/// The clone's CPU source: one tree, and the host beside it.
pub trait CloneSource {
    fn sample(&mut self) -> Sample;
    fn has_host(&self) -> bool;
}

/// One resolved pool's part of the split, kept alive by its readers. The
/// caller keeps it per (pool directory, worktree id) to [`CloneSplit::weigh`].
#[derive(Clone, Debug)]
pub struct Share {
    id: u64,
    tag: Weak<()>,
}

impl Share {
    /// Whether a reader of this share is still held (by a live pool).
    pub fn live(&self) -> bool {
        self.tag.strong_count() > 0
    }
}

/// A share and its readers, for the driver's `Worktree { tree, host }`.
pub struct Readers {
    pub share: Share,
    /// `None` without a source: the no-tree state (no gate, no `cores`).
    pub tree: Option<Box<dyn TreeCpu + Send>>,
    /// `None` without a source or when the source has no host.
    pub host: Option<Box<dyn HostCpu + Send>>,
}

/// The clone's one CPU source, split across its pools. Not `Send`: it owns
/// the source (`CloneCpu` is not `Send`); its readers are.
pub struct CloneSplit {
    source: Option<Box<dyn CloneSource>>,
    shared: Shared,
    next: u64,
    samples: u64,
}

impl CloneSplit {
    /// `source` `None` is the no-tree state (macOS, or no `/proc/<pid>`). A
    /// source is sampled once now: that is every reader's first window start.
    pub fn new(source: Option<Box<dyn CloneSource>>, mut clock: Clock) -> Self {
        let now = clock();
        let shared = Arc::new(Mutex::new(State {
            clock,
            tree: Chain::default(),
            host: Chain::default(),
            host_busy: 0.0,
            sampled: None,
            integrated: now,
            entries: BTreeMap::new(),
        }));
        let mut split = Self {
            source,
            shared,
            next: 0,
            samples: 0,
        };
        split.sample();
        split
    }

    pub fn has_tree(&self) -> bool {
        self.source.is_some()
    }

    pub fn has_host(&self) -> bool {
        self.source.as_ref().is_some_and(|s| s.has_host())
    }

    /// How many times the source was read.
    pub fn samples(&self) -> u64 {
        self.samples
    }

    /// A new share with its readers, for one resolved pool. Without a source
    /// both readers are `None` and the share is never live.
    pub fn readers(&mut self) -> Readers {
        self.next += 1;
        let id = self.next;
        if self.source.is_none() {
            return Readers {
                share: Share {
                    id,
                    tag: Weak::new(),
                },
                tree: None,
                host: None,
            };
        }
        let tag = Arc::new(());
        let mut state = lock(&self.shared);
        let now = (state.clock)();
        state.integrate(now);
        state.entries.insert(
            id,
            Entry {
                tag: Arc::downgrade(&tag),
                weight: 0,
                part: 0.0,
                active: 0.0,
                busy: 0.0,
                lived: 0.0,
            },
        );
        drop(state);
        let host: Option<Box<dyn HostCpu + Send>> = self.has_host().then(|| {
            Box::new(HostReader {
                shared: self.shared.clone(),
                _tag: tag.clone(),
                point: None,
            }) as Box<dyn HostCpu + Send>
        });
        Readers {
            share: Share {
                id,
                tag: Arc::downgrade(&tag),
            },
            tree: Some(Box::new(TreeReader {
                shared: self.shared.clone(),
                id,
                _tag: tag,
                point: None,
            })),
            host,
        }
    }

    /// The share's executing workers from now on: leased and unleased tiers
    /// that run, not stages waiting for a claim. Ignored for a dead share.
    pub fn weigh(&mut self, share: &Share, workers: usize) {
        let mut state = lock(&self.shared);
        let now = (state.clock)();
        state.integrate(now);
        if share.live()
            && let Some(e) = state.entries.get_mut(&share.id)
        {
            e.weight = workers;
        }
    }

    /// Reads the source once, unless the last read was less than
    /// [`SAMPLE_GAP_MS`] ago. Call before a round of looks and refreshes;
    /// every reader in the round answers from this sample. `true` when read.
    pub fn sample(&mut self) -> bool {
        let Some(source) = self.source.as_mut() else {
            return false;
        };
        let start = {
            let mut state = lock(&self.shared);
            let now = (state.clock)();
            if state.sampled.is_some_and(|at| now - at < SAMPLE_GAP_MS) {
                return false;
            }
            state.sampled
        };
        let sample = source.sample();
        self.samples += 1;
        let mut state = lock(&self.shared);
        let now = (state.clock)();
        let start = start.unwrap_or(now);
        state.apply(sample, start, now);
        true
    }
}
