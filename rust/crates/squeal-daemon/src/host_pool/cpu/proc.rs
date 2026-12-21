//! The clone's `/proc` source: 032-364's `CloneCpu`, with the times its own
//! reads took, so each window's length is the one `CloneCpu` measured.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use squeal_ps::capacity::CloneCpu;

use super::{CloneSource, Sample};

/// The daemon's tree and the host, read by `CloneCpu`.
pub struct ProcClone {
    cpu: CloneCpu,
    /// The clock values the last read took: the tree's first, the host's last.
    times: Rc<RefCell<Vec<f64>>>,
}

impl ProcClone {
    /// The tree of `pid` under `root`'s `/proc`, on the monotonic `clock`.
    /// `None` where `CloneCpu::open` gives none: the no-tree state.
    pub fn open(root: &Path, pid: u32, mut clock: Box<dyn FnMut() -> f64>) -> Option<Self> {
        let times = Rc::new(RefCell::new(Vec::new()));
        let seen = times.clone();
        let timed = Box::new(move || {
            let t = clock();
            seen.borrow_mut().push(t);
            t
        });
        let cpu = CloneCpu::open(root, pid, timed)?;
        Some(Self { cpu, times })
    }

    /// This process's tree under `/`.
    pub fn this_process() -> Option<Self> {
        let start = Instant::now();
        let clock = Box::new(move || start.elapsed().as_secs_f64() * 1000.0);
        Self::open(Path::new("/"), std::process::id(), clock)
    }
}

impl CloneSource for ProcClone {
    fn sample(&mut self) -> Sample {
        self.times.borrow_mut().clear();
        let window = self.cpu.read();
        let times = self.times.borrow();
        // No time taken would break both chains (NaN compares false).
        let tree_at = times.first().copied().unwrap_or(f64::NAN);
        let host_at = times.last().copied().unwrap_or(f64::NAN);
        Sample {
            tree: window.tree,
            tree_at,
            host: window.host,
            host_at,
        }
    }

    fn has_host(&self) -> bool {
        self.cpu.has_host()
    }
}
