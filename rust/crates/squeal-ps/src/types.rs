//! The values `PsSource` gives (`src/core/ps/source.ts`), each field as TypeScript types it.

use std::fmt;

use squeal_json::JsString;

/// `PsPlatform`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsPlatform {
    Linux,
    Darwin,
}

impl PsPlatform {
    pub fn as_str(self) -> &'static str {
        match self {
            PsPlatform::Linux => "linux",
            PsPlatform::Darwin => "darwin",
        }
    }
}

/// `MemoryKind`: `RssAnon + RssShmem` on Linux (`private`), RSS on macOS (`rss`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryKind {
    Private,
    Rss,
}

impl MemoryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MemoryKind::Private => "private",
            MemoryKind::Rss => "rss",
        }
    }
}

/// `ProcessRow`: one process of one table read.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessRow {
    pub pid: f64,
    pub ppid: f64,
    /// The command name: `MainThread`, `node`, `git`, ...
    pub comm: JsString,
    /// `R`, `S`, `T`, `Z`, ...; `None` where the platform does not give it. A `JsString`: the
    /// field after a stat line's `)` is cut by UTF-16 index, so it may start with a lone
    /// surrogate.
    pub state: Option<JsString>,
    /// When it started, in clock ticks after boot.
    pub start_ticks: f64,
    /// User plus system CPU it used, in clock ticks.
    pub cpu_ticks: f64,
    /// `cutime + cstime`; `None` where the platform does not give it.
    pub child_ticks: Option<f64>,
    pub nice: f64,
    /// Its owner; `None` when it cannot be read.
    pub uid: Option<f64>,
}

/// `ProcessMemory`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcessMemory {
    /// `RssAnon + RssShmem` in bytes on Linux; RSS on macOS.
    pub bytes: f64,
    /// `VmSwap` in bytes; `None` where it cannot be read.
    pub swap_bytes: Option<f64>,
}

/// `LockEntry["access"]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Read,
    Write,
}

impl Access {
    pub fn as_str(self) -> &'static str {
        match self {
            Access::Read => "read",
            Access::Write => "write",
        }
    }
}

/// A lock's byte range: `start` and `end`, `end` `None` for `EOF`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LockRange {
    pub start: f64,
    pub end: Option<f64>,
}

/// `LockEntry`: one line of `/proc/locks`.
#[derive(Debug, Clone, PartialEq)]
pub struct LockEntry {
    /// `POSIX`, `FLOCK`, `OFDLCK`, `LEASE`, ...
    pub kind: String,
    pub access: Access,
    /// `None` for an open file description lock (`-1`), and for any pid not above 0.
    pub pid: Option<f64>,
    /// `<major>:<minor>:<inode>`, the device in hex.
    pub file: String,
    /// A request waiting behind a held lock (`->`).
    pub blocked: bool,
    /// Absent (`None`) where the line gives no range.
    pub range: Option<LockRange>,
}

/// `UnixListener`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnixListener {
    pub file_inode: f64,
}

/// `CpuTimes`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuTimes {
    pub busy: f64,
    pub total: f64,
}

/// `HostReading["memoryPressure"]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MemoryPressure {
    pub some: f64,
    pub full: f64,
}

/// `HostReading`: the host files of one read.
#[derive(Debug, Clone, PartialEq)]
pub struct HostReading {
    pub load: Option<[f64; 3]>,
    pub cpu_pressure: Option<f64>,
    pub memory_pressure: Option<MemoryPressure>,
    pub mem_total: Option<f64>,
    pub mem_available: Option<f64>,
    pub swap_total: Option<f64>,
    pub swap_used: Option<f64>,
    pub cpu_time: Option<CpuTimes>,
    pub cpus: f64,
}

/// The macOS process table could not be read: TypeScript throws this message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableError;

impl fmt::Display for TableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the process table cannot be read: ps failed, is missing or timed out")
    }
}

impl std::error::Error for TableError {}
