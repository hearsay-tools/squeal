//! The pool's CPU window (TS `LockFilePool#read`, `#busy`, `#cores`).

use super::{HOST_WINDOW_MIN_MS, HostCpu, MARK_FRESH_MS, TreeCpu};

/// The tree and host readings over one window. Readings come from the
/// injected sources; the window's times are the pool's wall-clock `now`.
pub(super) struct Cpu {
    tree: Option<Box<dyn TreeCpu + Send>>,
    host: Option<Box<dyn HostCpu + Send>>,
    /// The tree's cores in the last refresh window; `None` until measured.
    pub measured: Option<f64>,
    read_at: Option<i64>,
    /// The host's busy cores beyond the tree, and the window's end.
    beyond: Option<(f64, i64)>,
}

impl Cpu {
    /// No tree means no host reading either (TS no-tree state).
    pub fn new(
        tree: Option<Box<dyn TreeCpu + Send>>,
        host: Option<Box<dyn HostCpu + Send>>,
    ) -> Self {
        let host = if tree.is_some() { host } else { None };
        Self {
            tree,
            host,
            measured: None,
            read_at: None,
            beyond: None,
        }
    }

    pub fn has_tree(&self) -> bool {
        self.tree.is_some()
    }

    /// The cores the pool's tiers use: as measured, else one per worker;
    /// `None` without a tree.
    pub fn cores(&self, workers: usize) -> Option<f64> {
        self.tree.as_ref()?;
        Some(self.measured.unwrap_or(workers as f64))
    }

    /// A new window starts: the held workers stand for the tree's cores.
    pub fn restart(&mut self, now: i64) {
        self.measured = None;
        if let Some(tree) = &mut self.tree {
            tree.reset();
        }
        self.read(now);
    }

    /// The host's busy cores beyond the tree plus `cores`. The window is
    /// read again once 1 s old and counts nothing once 30 s old.
    pub fn busy(&mut self, cores: f64, now: i64) -> Option<f64> {
        self.host.as_ref()?;
        if self
            .read_at
            .is_some_and(|at| now - at >= HOST_WINDOW_MIN_MS)
        {
            self.read(now);
        }
        let (beyond, at) = self.beyond?;
        (now - at < MARK_FRESH_MS).then_some(beyond + cores)
    }

    /// Reads the tree and the host over one window; the tree's cores.
    pub fn read(&mut self, now: i64) -> Option<f64> {
        let tree = self.tree.as_mut().and_then(|t| t.read());
        let host = self.host.as_mut().and_then(|h| h.read());
        self.read_at = Some(now);
        if let (Some(tree), Some(host)) = (tree, host) {
            self.beyond = Some(((host - tree).max(0.0), now));
        }
        tree
    }
}
