//! The split's shared state and its per-share readers. Readers hold the
//! state behind a mutex and never read the source: `CloneSplit::sample` does.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use squeal_scheduler::capacity::host::{HostCpu, TreeCpu};

use super::{Clock, SAMPLE_STALE_MS, Sample};

/// A measure's chain of good windows. A failed window starts a new epoch at
/// its end; a reader's window across epochs reads `None`.
#[derive(Default)]
pub(super) struct Chain {
    pub(super) epoch: u64,
    pub(super) at: Option<f64>,
}

pub(super) struct Entry {
    pub(super) tag: Weak<()>,
    pub(super) weight: usize,
    /// Since the last sample, on the agent's clock: the share's fraction of
    /// the clone's workers integrated over time, and the time it had any.
    pub(super) part: f64,
    pub(super) active: f64,
    /// Cumulative over good tree windows, on the source's clock: the busy ms
    /// charged to the share and the ms it had workers.
    pub(super) busy: f64,
    pub(super) lived: f64,
}

pub(super) struct State {
    pub(super) clock: Clock,
    pub(super) tree: Chain,
    pub(super) host: Chain,
    /// Cumulative host busy ms over good host windows.
    pub(super) host_busy: f64,
    /// The agent's clock at the latest sample, and at the last integration.
    pub(super) sampled: Option<f64>,
    pub(super) integrated: f64,
    pub(super) entries: BTreeMap<u64, Entry>,
}

impl State {
    /// Integrates the live shares' fractions up to `now`. A share whose
    /// readers are gone counts nothing for the whole interval since the last
    /// integration: weigh a retiring root down before it retires for an exact
    /// split; otherwise its survivors are charged its last part (more CPU,
    /// never less).
    pub(super) fn integrate(&mut self, now: f64) {
        let dt = now - self.integrated;
        self.integrated = now;
        if dt.is_nan() || dt <= 0.0 {
            return;
        }
        let live = |e: &Entry| e.weight > 0 && e.tag.strong_count() > 0;
        let total: usize = self
            .entries
            .values()
            .filter(|e| live(e))
            .map(|e| e.weight)
            .sum();
        if total == 0 {
            return;
        }
        for e in self.entries.values_mut().filter(|e| live(e)) {
            e.part += e.weight as f64 / total as f64 * dt;
            e.active += dt;
        }
    }

    /// Charges a sample taken at `now` (agent clock) whose span began at `start`.
    pub(super) fn apply(&mut self, s: Sample, start: f64, now: f64) {
        self.integrate(now);
        let span = now - start;
        match (s.tree, self.tree.at) {
            (Some(cores), Some(prev)) if s.tree_at > prev && cores.is_finite() => {
                let window = s.tree_at - prev;
                if span > 0.0 {
                    for e in self.entries.values_mut() {
                        e.busy += cores * window * (e.part / span);
                        e.lived += window * (e.active / span);
                    }
                }
            }
            _ => self.tree.epoch += 1,
        }
        self.tree.at = Some(s.tree_at);
        match (s.host, self.host.at) {
            (Some(busy), Some(prev)) if s.host_at > prev && busy.is_finite() => {
                self.host_busy += busy * (s.host_at - prev);
            }
            _ => self.host.epoch += 1,
        }
        self.host.at = Some(s.host_at);
        for e in self.entries.values_mut() {
            e.part = 0.0;
            e.active = 0.0;
        }
        self.entries.retain(|_, e| e.tag.strong_count() > 0);
        self.sampled = Some(now);
    }

    /// The latest sample is recent enough to answer a read.
    fn current(&mut self) -> bool {
        let now = (self.clock)();
        self.sampled.is_some_and(|at| now - at < SAMPLE_STALE_MS)
    }
}

pub(super) type Shared = Arc<Mutex<State>>;

pub(super) fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One share's tree: the cores charged to it per ms it had workers, over its
/// own window since its last read.
pub(super) struct TreeReader {
    pub(super) shared: Shared,
    pub(super) id: u64,
    pub(super) _tag: Arc<()>,
    /// Epoch, busy ms and lived ms at the last read.
    pub(super) point: Option<(u64, f64, f64)>,
}

impl TreeCpu for TreeReader {
    fn read(&mut self) -> Option<f64> {
        let mut state = lock(&self.shared);
        if !state.current() {
            return None;
        }
        let epoch = state.tree.epoch;
        let e = state.entries.get(&self.id)?;
        let now = (epoch, e.busy, e.lived);
        let last = self.point.replace(now)?;
        let lived = now.2 - last.2;
        (last.0 == epoch && lived > 0.0).then(|| (now.1 - last.1) / lived)
    }

    fn reset(&mut self) {
        self.point = None;
    }
}

/// The host's busy cores over the share's own window; not split.
pub(super) struct HostReader {
    pub(super) shared: Shared,
    pub(super) _tag: Arc<()>,
    /// Epoch, busy ms and window end at the last read.
    pub(super) point: Option<(u64, f64, f64)>,
}

impl HostCpu for HostReader {
    fn read(&mut self) -> Option<f64> {
        let mut state = lock(&self.shared);
        if !state.current() {
            return None;
        }
        let now = (state.host.epoch, state.host_busy, state.host.at?);
        let last = self.point.replace(now)?;
        let span = now.2 - last.2;
        (last.0 == now.0 && span > 0.0).then(|| (now.1 - last.1) / span)
    }
}
