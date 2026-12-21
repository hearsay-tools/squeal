//! A fake clone source on the test's monotonic clock: cumulative busy ms
//! accrued at rates the test sets, read as `CloneCpu` reads `/proc`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use squeal_daemon::host_pool::cpu::{CloneSource, Sample};

/// Which of TS's three CPU source states the clone has.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Src {
    /// No tree (macOS, or no `/proc/<pid>`).
    None,
    /// A tree without a host reading.
    Tree,
    /// Both.
    Both,
}

/// Cumulative busy ms of the tree and the host, accrued at the rates set;
/// a rate of `None` cannot be read.
pub struct Meter {
    pub at: u64,
    pub tree: f64,
    pub host: f64,
    pub rates: (Option<f64>, Option<f64>),
}

impl Meter {
    pub fn accrue(&mut self, now: u64) {
        let dt = now.saturating_sub(self.at) as f64;
        self.tree += self.rates.0.unwrap_or(0.0) * dt;
        self.host += self.rates.1.unwrap_or(0.0) * dt;
        self.at = now;
    }
}

/// A clone source like `CloneCpu`: each value is the average over the
/// window since the previous read, `None` at the first and until two good
/// reads after a failure.
pub struct Fake {
    pub mono: Arc<AtomicU64>,
    pub meter: Arc<Mutex<Meter>>,
    pub has_host: bool,
    pub last: Option<(u64, f64, f64, bool, bool)>,
    pub reads: Arc<AtomicU64>,
}

impl CloneSource for Fake {
    fn sample(&mut self) -> Sample {
        self.reads.fetch_add(1, Ordering::SeqCst);
        let now = self.mono.load(Ordering::SeqCst);
        let mut m = self.meter.lock().unwrap();
        m.accrue(now);
        let ok = (m.rates.0.is_some(), m.rates.1.is_some() && self.has_host);
        let prev = self.last.replace((now, m.tree, m.host, ok.0, ok.1));
        let rate = |cum: f64, was: f64, at: u64| (cum - was) / (now - at) as f64;
        let (mut tree, mut host) = (None, None);
        if let Some((at, t, h, tok, hok)) = prev
            && now > at
        {
            tree = (ok.0 && tok).then(|| rate(m.tree, t, at));
            host = (ok.1 && hok).then(|| rate(m.host, h, at));
        }
        Sample {
            tree,
            tree_at: now as f64,
            host,
            host_at: now as f64,
        }
    }

    fn has_host(&self) -> bool {
        self.has_host
    }
}
