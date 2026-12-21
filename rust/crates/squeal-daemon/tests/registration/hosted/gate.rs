//! The resolver every hosted test registers: the real settings read (403)
//! behind a gate that can hold, fail or rename per root, and that counts
//! calls and records the real read's errors.
use crate::daemon::host_pool::settings::{self as host_settings, Inputs};
use crate::daemon::registration::hosted::{Resolve, Root};
use crate::hp;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// What the resolver does for one root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Pass,
    /// Waits until `Gate::release`.
    Hold,
    Fail,
    /// Returns a `Config` naming another worktree id.
    Rename,
}

#[derive(Default)]
struct State {
    steps: HashMap<PathBuf, Step>,
    calls: HashMap<PathBuf, usize>,
    /// Wall ms each root's resolver returned.
    returned: HashMap<PathBuf, i64>,
    holding: HashMap<PathBuf, bool>,
    /// The kind and text of each root's last real `settings::resolve` error.
    refused: HashMap<PathBuf, (io::ErrorKind, String)>,
}

/// Shared with the resolver: per-root steps, call counts and return times.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<State>, Condvar)>);

impl Gate {
    pub fn set(&self, root: &Path, step: Step) {
        let (state, changed) = &*self.0;
        state.lock().unwrap().steps.insert(root.into(), step);
        changed.notify_all();
    }
    pub fn release(&self, root: &Path) {
        self.set(root, Step::Pass);
    }
    pub fn calls(&self, root: &Path) -> usize {
        let state = self.0.0.lock().unwrap();
        state.calls.get(root).copied().unwrap_or(0)
    }
    pub fn returned(&self, root: &Path) -> Option<i64> {
        self.0.0.lock().unwrap().returned.get(root).copied()
    }
    /// The last error the real settings read gave `root`, if any.
    pub fn refused(&self, root: &Path) -> Option<(io::ErrorKind, String)> {
        self.0.0.lock().unwrap().refused.get(root).cloned()
    }
    fn record(&self, root: &Path, e: &io::Error) {
        let mut s = self.0.0.lock().unwrap();
        s.refused.insert(root.into(), (e.kind(), e.to_string()));
    }
    /// Waits until `root`'s resolver is inside a `Hold`.
    pub fn holding(&self, root: &Path) {
        let (state, changed) = &*self.0;
        let by = Instant::now() + Duration::from_secs(15);
        let mut s = state.lock().unwrap();
        while !s.holding.get(root).copied().unwrap_or(false) {
            let left = by
                .checked_duration_since(Instant::now())
                .expect("never held");
            s = changed.wait_timeout(s, left).unwrap().0;
        }
    }
    /// Whether the `Config` should name another id.
    fn enter(&self, root: &Path) -> io::Result<bool> {
        let (state, changed) = &*self.0;
        let mut s = state.lock().unwrap();
        *s.calls.entry(root.into()).or_default() += 1;
        loop {
            match s.steps.get(root).copied().unwrap_or(Step::Pass) {
                Step::Pass => break,
                Step::Rename => {
                    s.returned.insert(root.into(), hp::wall_ms());
                    return Ok(true);
                }
                Step::Fail => return Err(io::Error::other("resolution refused")),
                Step::Hold => {
                    s.holding.insert(root.into(), true);
                    changed.notify_all();
                    s = changed.wait(s).unwrap();
                }
            }
        }
        s.holding.insert(root.into(), false);
        s.returned.insert(root.into(), hp::wall_ms());
        Ok(false)
    }
}

/// Gate the real settings read to test refusal, delay and replacement.
pub fn resolver(gate: Gate, cpus: usize) -> Resolve {
    Box::new(move |r: &Root<'_>| {
        let rename = gate.enter(r.root)?;
        let inputs = Inputs {
            worktree_id: r.worktree_id,
            root: r.root,
            common_dir: r.common_dir,
            env: r.env,
            cpus,
        };
        let resolved = host_settings::resolve(&inputs);
        if let Err(e) = &resolved {
            gate.record(r.root, e);
        }
        let mut config = resolved?.config;
        if rename {
            config.id = "another-worktree".into();
        }
        Ok(config)
    })
}
