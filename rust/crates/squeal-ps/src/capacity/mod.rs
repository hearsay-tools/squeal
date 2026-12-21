//! One clone's CPU windows for the execution-host pool (row 032-364; 011 C10 Size, rows 011-98
//! and 011-182): TypeScript 0.1.812 `src/core/capacity/cores.ts`' `createTreeCpu` and
//! `createHostCpu`, read together as `pool.ts`' `#read` reads them.
//!
//! [`CloneCpu`] measures the daemon's process tree (its own CPU, its children's, what they
//! started and the children they reaped) with `squeal ps`' arithmetic ([`measure`]), and beside
//! it the host's busy cores from `/proc/stat`, `%nice` included. It lists the tree from the
//! daemon down through its processes' threads' `children` files and reads only those
//! processes: it never scans `/proc`. It is synchronous and keeps two samples; it has no timer,
//! no policy and no per-root split. The daemon's agent thread owns it and splits one
//! [`CpuWindow`] across its roots.
//!
//! The three TypeScript states: no tree ([`CloneCpu::open`] gives `None`: `/proc/<pid>` cannot
//! be read, as on macOS), a tree without a host (`/proc/stat` had no `cpu` line at open), and
//! both. `NOTES.md` maps each TypeScript branch to its test.
//!
//! [`measure`]: crate::model::measure::measure

mod host;
mod tree;

use std::path::Path;
use std::time::Instant;

use squeal_presence::host::ProcRoot;

use crate::ProcSource;
use host::HostWindow;
use tree::TreeWindow;

/// A monotonic clock in milliseconds (`performance.now`); only differences count.
pub type Clock = Box<dyn FnMut() -> f64>;

/// One paired read of a clone's tree and the host.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuWindow {
    /// The cores the tree used since the previous read (TypeScript `TreeCpu.read`). `None` at
    /// the first read after [`CloneCpu::open`] or [`CloneCpu::reset`], when the daemon's own
    /// process cannot be read now or could not be at the previous read, and when the window
    /// is not positive.
    pub tree: Option<f64>,
    /// The cores the host's CPUs were busy since the previous read, `%nice` included
    /// (TypeScript `HostCpu.read`). Always `None` without a host source; otherwise `None` at
    /// the first read, when `/proc/stat` cannot be read now or could not be at the previous
    /// read, and when the clock did not advance.
    pub host: Option<f64>,
    /// How many processes this read listed in the tree, the daemon included: the processes
    /// whose `stat` it opened (one `stat` read each, beside one `task` listing and one
    /// `children` read per thread). A process that left between the listing and its `stat`
    /// is counted but has no row. Cost visibility only; it is not a CPU value.
    pub processes: usize,
}

/// One daemon's tree and the host, read in one call on the agent thread.
pub struct CloneCpu {
    tree: TreeWindow,
    host: Option<HostWindow>,
    now: Clock,
}

impl CloneCpu {
    /// The tree of `pid` under `root`'s `/proc` (`/` but in tests), with `now` as its clock.
    /// `None` where `pid`'s process cannot be read: no tree, no CPU gate (TypeScript
    /// `createTreeCpu` gives `null`). The host source is probed only when the tree exists, as
    /// the TypeScript pool drops its host without a tree.
    pub fn open(root: &Path, pid: u32, now: Clock) -> Option<Self> {
        let proc = ProcRoot::new(root);
        let source = ProcSource::new(root);
        let tree = TreeWindow::open(f64::from(pid), proc.clone(), source)?;
        Some(Self {
            tree,
            host: HostWindow::open(proc),
            now,
        })
    }

    /// This process's tree under `/`, on a monotonic clock started now.
    pub fn this_process() -> Option<Self> {
        let start = Instant::now();
        let now: Clock = Box::new(move || start.elapsed().as_secs_f64() * 1000.0);
        Self::open(Path::new("/"), std::process::id(), now)
    }

    /// Whether the host's CPU is read beside the tree.
    pub fn has_host(&self) -> bool {
        self.host.is_some()
    }

    /// Reads the tree, then the host, each window since its own previous read; each takes the
    /// clock after its own files, as TypeScript's do.
    pub fn read(&mut self) -> CpuWindow {
        let (tree, processes) = self.tree.read(&mut self.now);
        let host = self.host.as_mut().and_then(|h| h.read(&mut self.now));
        CpuWindow {
            tree,
            host,
            processes,
        }
    }

    /// The tree's next read starts a window (TypeScript `TreeCpu.reset`). The host's window
    /// continues: TypeScript's `HostCpu` has no reset.
    pub fn reset(&mut self) {
        self.tree.reset();
    }
}
