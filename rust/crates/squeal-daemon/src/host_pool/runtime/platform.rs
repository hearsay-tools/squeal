//! The process's own facts for the execution host (row 032-400): its real
//! uid and pid (holder rows, marks, the pool directory's owner check), the
//! wall clock (marks and holder rows), and where the clone's CPU is read.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use super::super::cpu::{CloneSource, ProcClone};

/// Where the agent thread reads the clone's CPU.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CpuSource {
    /// The tree of [`Platform::pid`] and the host under this root's `/proc`
    /// (`/` but in tests). Where the tree cannot be read (macOS, no `/proc`,
    /// the process gone) the agent runs with no tree: no CPU gate.
    Proc(PathBuf),
    /// No CPU source: no gate, no `cores` in marks.
    Absent,
    /// Test fault: opening it panics, so the thread dies at each start.
    #[cfg(feature = "dev-harness")]
    Broken,
}

/// What the agent thread actually opened: TypeScript's three CPU states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// No tree: no gate, no `cores` (and then no host either).
    Absent,
    /// The tree without a host reading: the pool gates on marks alone.
    Tree,
    TreeAndHost,
}

/// The process identity, wall clock and CPU source the host agent uses.
pub struct Platform {
    pub uid: u32,
    pub pid: u32,
    /// Epoch ms. Marks, holder rows and `since` only; never compared with
    /// the clone's monotonic clock.
    pub wall: Arc<dyn Fn() -> i64 + Send + Sync>,
    pub cpu: CpuSource,
}

impl Platform {
    /// This process: its real uid (`process.getuid()`), its pid, the system
    /// wall clock and its own tree under `/`.
    pub fn current() -> Self {
        Self {
            uid: squeal_presence::host::uid(),
            pid: std::process::id(),
            wall: Arc::new(wall_ms),
            cpu: CpuSource::Proc(PathBuf::from("/")),
        }
    }
}

/// The system wall clock in epoch ms; 0 before the epoch.
pub fn wall_ms() -> i64 {
    (SystemTime::now().duration_since(UNIX_EPOCH))
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Opens `cpu` for `pid` on the agent thread (the source is not `Send`),
/// on the clone's clock from `origin`.
pub(super) fn open(cpu: &CpuSource, pid: u32, origin: Instant) -> Option<Box<dyn CloneSource>> {
    let root = match cpu {
        CpuSource::Proc(root) => root,
        CpuSource::Absent => return None,
        #[cfg(feature = "dev-harness")]
        CpuSource::Broken => panic!("a broken host, for a test"),
    };
    let clock = Box::new(move || millis(origin));
    let source = ProcClone::open(root, pid, clock)?;
    Some(Box::new(source))
}

/// The clone's monotonic ms since `origin`, fractional.
pub(super) fn millis(origin: Instant) -> f64 {
    origin.elapsed().as_secs_f64() * 1000.0
}
