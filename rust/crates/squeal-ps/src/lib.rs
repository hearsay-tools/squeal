//! The host source of `squeal ps` (spec 014 D11; spec 032 Wave 3, row 032-18): the one
//! interface every `ps` stage reads the host through, `src/core/ps/source.ts`'s `PsSource`.
//!
//! [`ProcSource`] reads `/proc` under a root it is given, as `createProcSource({ root, run })`
//! does, and runs only `ss -xle`; [`DarwinSource`] reads `ps`, `vm_stat`, `sysctl` and the
//! host reads Node takes from libuv. Every read is synchronous and serial. No read fails: a
//! process that left between two reads, a file of another user and a file the platform does not
//! have all read as `None`, except the macOS process table, which TypeScript throws for
//! ([`TableError`]). Nothing here writes, signals or connects.
//!
//! Every number is `f64`, as TypeScript's `number`: pids too, since a pid read from a directory
//! name or a `ps` line is `Number(text)`. The golden cases are
//! `test/contracts/ps-source/ps-source.jsonl`; `NOTES.md` maps each TypeScript branch to them.

pub mod capacity;
pub mod command;
mod darwin;
mod darwin_os;
mod darwin_parse;
mod date;
mod file_key;
mod js;
pub mod model;
mod proc;
mod proc_parse;
mod render;
mod run;
pub mod snapshot;
mod table;
mod types;

pub use darwin::DarwinSource;
#[cfg(target_os = "macos")]
pub use darwin_os::MacOs;
pub use darwin_os::{CpuMs, DarwinOs};
#[cfg(unix)]
pub use date::LocalZone;
pub use date::{Zone, local_time_ms};
pub use proc::ProcSource;
pub use run::{CommandRunner, exec_file, run_command};
pub use squeal_presence::host::ProcRoot;
pub use table::ProcessTable;
pub use types::{
    Access, CpuTimes, HostReading, LockEntry, LockRange, MemoryKind, MemoryPressure, ProcessMemory,
    ProcessRow, PsPlatform, TableError, UnixListener,
};

use std::path::Path;

/// `PsSource`: what every `ps` stage reads of the host.
pub trait PsSource {
    fn platform(&self) -> PsPlatform;
    /// What `memory` measures: `RssAnon + RssShmem` on Linux, RSS on macOS.
    fn memory_kind(&self) -> MemoryKind;
    /// Whether `mark_of` reads marks at all.
    fn reads_marks(&self) -> bool;
    /// Ticks per second of `start_ticks`, `cpu_ticks` and `child_ticks`.
    fn clock_ticks(&self) -> f64;
    /// When the host booted, epoch milliseconds; `None` when it cannot be read.
    fn boot_time(&self) -> Option<f64>;
    /// Every process, or only `pids`; with `since`, also each process whose pid `since` does not
    /// hold. Rows in TypeScript's `Map` order. Only the macOS source fails (its `ps` failed).
    fn process_table(
        &self,
        pids: Option<&[f64]>,
        since: Option<&ProcessTable>,
    ) -> Result<ProcessTable, TableError>;
    /// Its arguments; `None` when it left or they cannot be read.
    fn cmdline(&self, pid: f64) -> Option<Vec<String>>;
    /// Its `SQUEAL_DAEMON_CHILD` value; `None` without one. It never returns, keeps or logs any
    /// other environment value.
    fn mark_of(&self, pid: f64) -> Option<String>;
    /// `None` when it left, has no memory of its own or cannot be read.
    fn memory(&self, pid: f64) -> Option<ProcessMemory>;
    /// The targets of its open file descriptors, by descriptor number; `None` when unreadable.
    fn fds(&self, pid: f64) -> Option<Vec<String>>;
    /// The files it has open that `wanted` picks, each with whether it holds a POSIX write lock
    /// through that descriptor; `None` there when that cannot be told.
    fn open_locks(
        &self,
        pid: f64,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Option<Vec<(String, Option<bool>)>> {
        let paths = self.fds(pid)?.into_iter().filter(|p| wanted(p));
        Some(paths.map(|p| (p, None)).collect())
    }
    /// A foreground native daemon may have started with a relative worktree path.
    /// Its open descriptor identifies the clone, but does not prove ownership.
    fn lifetime_lock_path(&self, pid: f64) -> Option<std::path::PathBuf> {
        self.fds(pid)?
            .into_iter()
            .map(std::path::PathBuf::from)
            .find(|p| p.is_absolute() && p.ends_with(".git/squeal/daemon-lifetime.lock"))
    }
    /// A clone lifetime lock held through this process's descriptor, including a lock
    /// inherited from a launcher whose PID may still appear in the system lock table.
    fn lifetime_lock_held(&self, _pid: f64, _path: &Path) -> Option<bool> {
        None
    }
    /// Every lock of `/proc/locks`; `None` without it.
    fn locks(&self) -> Option<Vec<LockEntry>>;
    /// The key `locks` names `path` by; `None` when it is missing or the platform has no locks.
    fn file_key(&self, path: &Path) -> Option<String>;
    /// Every listening unix socket; `None` without `ss` or without its file inodes.
    fn unix_listeners(&self) -> Option<Vec<UnixListener>>;
    /// The PID namespace pids mean something in; `None` without one.
    fn pid_namespace(&self) -> Option<String>;
    fn host(&self) -> HostReading;
}

/// `ticksToMs`: ticks of `clock_ticks` per second as milliseconds.
pub fn ticks_to_ms(ticks: f64, clock_ticks: f64) -> f64 {
    (ticks * 1000.0) / clock_ticks
}

/// The source for this machine: `/proc` at `/` on Linux, `ps` on macOS, none elsewhere (as
/// `squeal ps` refuses other platforms).
pub fn host_source() -> Option<Box<dyn PsSource>> {
    if cfg!(target_os = "linux") {
        return Some(Box::new(ProcSource::new(Path::new("/"))));
    }
    #[cfg(target_os = "macos")]
    return Some(Box::new(DarwinSource::host()));
    #[cfg(not(target_os = "macos"))]
    None
}
