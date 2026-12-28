//! `createProcSource({ root, availableParallelism, run })` (`src/core/ps/proc.ts`): the Linux
//! source. It reads `/proc` under its root, which tests replace with a fixture tree, and runs
//! only `ss -xle`. A file that cannot be read is a process that left, another user's or one
//! this kernel does not have: it reads as `None`.

use std::path::Path;

use crate::file_key::inode_of;
use crate::js::{number_text, string_to_number};
use crate::proc_parse::{
    ListenerLine, boot_time, cpu_time, kilobytes, listener_line, lock_line, pressure, stat_row,
};
use crate::run::{CommandRunner, run_command};
use crate::types::{
    HostReading, LockEntry, MemoryKind, MemoryPressure, ProcessMemory, PsPlatform, TableError,
    UnixListener,
};
use crate::{ProcRoot, ProcessTable, PsSource};

/// `TICKS_PER_SECOND` (`src/core/daemon/terminate.ts`).
const TICKS_PER_SECOND: f64 = 100.0;
/// `${CHILD_VARIABLE}=`, the only environment entry `mark_of` reads.
const MARK: &[u8] = b"SQUEAL_DAEMON_CHILD=";

/// The Linux source.
pub struct ProcSource {
    proc: ProcRoot,
    cpus: Box<dyn Fn() -> f64>,
    run: CommandRunner,
}

impl ProcSource {
    /// `createProcSource({ root })`: `/proc` under `root`, the real CPU count and `ss`.
    pub fn new(root: &Path) -> Self {
        Self {
            proc: ProcRoot::new(root),
            cpus: Box::new(available_parallelism),
            run: Box::new(run_command),
        }
    }

    /// `availableParallelism` replaced.
    pub fn with_cpus(mut self, cpus: impl Fn() -> f64 + 'static) -> Self {
        self.cpus = Box::new(cpus);
        self
    }

    /// `run` replaced: what runs `ss -xle`.
    pub fn with_runner(mut self, run: impl Fn(&str, &[&str]) -> Option<String> + 'static) -> Self {
        self.run = Box::new(run);
        self
    }

    /// `#pids()`: the numbered names of `/proc` as numbers, in `readdir`'s order.
    fn pids(&self) -> Vec<f64> {
        let names = self.proc.names("").unwrap_or_default();
        names.iter().filter_map(|name| pid_of(name)).collect()
    }

    fn row(&self, pid: f64) -> Option<crate::ProcessRow> {
        let dir = number_text(pid);
        let text = self.proc.text(&format!("{dir}/stat"))?;
        stat_row(pid, &text, || self.proc.uid(&dir))
    }
}

/// `isPid(name)` then `Number(name)`: ASCII digits only.
fn pid_of(name: &[u8]) -> Option<f64> {
    if name.is_empty() || !name.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(name).ok().map(string_to_number)
}

/// `os.availableParallelism()`: Rust's reading, which follows the affinity mask and a cgroup's
/// CPU quota as libuv does (`squeal-presence`'s `host::load` says where they differ).
fn available_parallelism() -> f64 {
    std::thread::available_parallelism().map_or(1.0, |n| n.get() as f64)
}

impl PsSource for ProcSource {
    fn platform(&self) -> PsPlatform {
        PsPlatform::Linux
    }

    fn memory_kind(&self) -> MemoryKind {
        MemoryKind::Private
    }

    fn reads_marks(&self) -> bool {
        true
    }

    fn clock_ticks(&self) -> f64 {
        TICKS_PER_SECOND
    }

    fn boot_time(&self) -> Option<f64> {
        boot_time(self.proc.text("stat").as_deref())
    }

    fn process_table(
        &self,
        pids: Option<&[f64]>,
        since: Option<&ProcessTable>,
    ) -> Result<ProcessTable, TableError> {
        let born: Vec<f64> = match since {
            None => Vec::new(),
            Some(since) => self
                .pids()
                .into_iter()
                .filter(|&pid| !since.contains(pid))
                .collect(),
        };
        let wanted = match pids {
            None => self.pids(),
            // `new Set([...pids, ...born])`: first occurrence kept.
            Some(pids) => {
                let mut seen = ProcessTable::new();
                let mut wanted = Vec::new();
                for &pid in pids.iter().chain(&born) {
                    if !seen.contains(pid) {
                        seen.insert(placeholder(pid));
                        wanted.push(pid);
                    }
                }
                wanted
            }
        };
        Ok(wanted.into_iter().filter_map(|pid| self.row(pid)).collect())
    }

    fn cmdline(&self, pid: f64) -> Option<Vec<String>> {
        let text = self.proc.text(&format!("{}/cmdline", number_text(pid)))?;
        let mut args: Vec<String> = text.split('\0').map(str::to_owned).collect();
        if args.last().is_some_and(String::is_empty) {
            args.pop();
        }
        Some(args)
    }

    fn mark_of(&self, pid: f64) -> Option<String> {
        let bytes = self
            .proc
            .bytes(&format!("{}/environ", number_text(pid)))
            .ok()?;
        let mut from = 0;
        while let Some(found) = find(&bytes, MARK, from) {
            if found > 0 && bytes[found - 1] != 0 {
                from = found + 1;
                continue;
            }
            let start = found + MARK.len();
            let end = find(&bytes, b"\0", start).unwrap_or(bytes.len());
            return Some(String::from_utf8_lossy(&bytes[start..end]).into_owned());
        }
        None
    }

    fn memory(&self, pid: f64) -> Option<ProcessMemory> {
        let status = kilobytes(
            self.proc
                .text(&format!("{}/status", number_text(pid)))
                .as_deref(),
        );
        let anon = *status.get("RssAnon")?;
        let shmem = *status.get("RssShmem")?;
        Some(ProcessMemory {
            bytes: anon + shmem,
            swap_bytes: status.get("VmSwap").copied(),
        })
    }

    fn fds(&self, pid: f64) -> Option<Vec<String>> {
        let dir = format!("{}/fd", number_text(pid));
        let names = self.proc.names(&dir)?;
        let mut fds: Vec<f64> = names.iter().filter_map(|name| pid_of(name)).collect();
        // `sort((a, b) => a - b)`: stable, numbers only.
        fds.sort_by(|a, b| a.total_cmp(b));
        // An fd closed between the listing and its link is no longer open: it is left out.
        Some(
            fds.into_iter()
                .filter_map(|fd| self.proc.link(&format!("{dir}/{}", number_text(fd))))
                .collect(),
        )
    }

    /// By `fdinfo`, which the kernel writes under the file's own lock. `/proc/locks` is built in
    /// pieces: while other processes take and drop locks, a read can skip one that is held.
    fn open_locks(
        &self,
        pid: f64,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Option<Vec<(String, Option<bool>)>> {
        let pid = number_text(pid);
        let mut found = Vec::new();
        for name in self.proc.names(&format!("{pid}/fd"))? {
            let Some(fd) = pid_of(&name) else { continue };
            let fd = number_text(fd);
            let link = || self.proc.link(&format!("{pid}/fd/{fd}"));
            let Some(path) = link().filter(|p| wanted(p)) else {
                continue;
            };
            let info = self.proc.text(&format!("{pid}/fdinfo/{fd}"));
            // Closed meanwhile: the number can name another file now.
            if link().as_ref() != Some(&path) {
                continue;
            }
            // It can have named another file between two equal links. By inode, as
            // `lock_holders.rs`: btrfs shows another device there than `stat`.
            let key = self.file_key(Path::new(&path));
            let held = info.zip(key).and_then(|(info, key)| {
                let locks: Vec<_> = info
                    .lines()
                    .filter_map(|line| lock_line(line.strip_prefix("lock:")?))
                    .collect();
                let own = locks.iter().all(|l| inode_of(&l.file) == inode_of(&key));
                own.then(|| {
                    locks.iter().any(|l| {
                        l.kind == "POSIX" && !l.blocked && l.access == crate::Access::Write
                    })
                })
            });
            found.push((path, held));
        }
        Some(found)
    }

    fn lifetime_lock_held(&self, pid: f64, path: &Path) -> Option<bool> {
        let key = self.file_key(path)?;
        let pid = number_text(pid);
        let mut held = Some(false);
        for name in self.proc.names(&format!("{pid}/fd"))? {
            let Some(fd) = pid_of(&name) else { continue };
            if self.proc.link(&format!("{pid}/fd/{fd}")).as_deref() != path.to_str() {
                continue;
            }
            // An open file alone is not proof: a contender can open the same inode.
            let Some(info) = self.proc.text(&format!("{pid}/fdinfo/{fd}")) else {
                held = None;
                continue;
            };
            if info
                .lines()
                .filter_map(|line| lock_line(line.strip_prefix("lock:")?))
                .any(|l| {
                    l.file == key
                        && l.kind == "FLOCK"
                        && !l.blocked
                        && l.access == crate::Access::Write
                })
            {
                return Some(true);
            }
        }
        held
    }

    fn locks(&self) -> Option<Vec<LockEntry>> {
        let text = self.proc.text("locks")?;
        Some(text.split('\n').filter_map(lock_line).collect())
    }

    fn file_key(&self, path: &Path) -> Option<String> {
        crate::file_key::file_key(path)
    }

    fn unix_listeners(&self) -> Option<Vec<UnixListener>> {
        let text = (self.run)("ss", &["-xle"])?;
        let mut listeners = Vec::new();
        for line in text.split('\n') {
            match listener_line(line) {
                ListenerLine::Listener(listener) => listeners.push(listener),
                // Without unix_diag ss reads `/proc/net/unix`, which has no file inode (#294).
                ListenerLine::NoInode => return None,
                ListenerLine::Other | ListenerLine::Unnamed => {}
            }
        }
        Some(listeners)
    }

    fn pid_namespace(&self) -> Option<String> {
        self.proc.pid_namespace()
    }

    fn host(&self) -> HostReading {
        let loadavg = self.proc.text("loadavg").unwrap_or_default();
        let load: Vec<f64> = loadavg.split(' ').take(3).map(string_to_number).collect();
        let cpu = pressure(self.proc.text("pressure/cpu").as_deref());
        let memory = pressure(self.proc.text("pressure/memory").as_deref());
        let meminfo = kilobytes(self.proc.text("meminfo").as_deref());
        let swap_total = meminfo.get("SwapTotal").copied();
        let swap_free = meminfo.get("SwapFree").copied();
        HostReading {
            load: (load.len() == 3 && load.iter().all(|x| x.is_finite()))
                .then(|| [load[0], load[1], load[2]]),
            cpu_pressure: cpu.get("some").copied(),
            memory_pressure: match (memory.get("some"), memory.get("full")) {
                (Some(&some), Some(&full)) => Some(MemoryPressure { some, full }),
                _ => None,
            },
            mem_total: meminfo.get("MemTotal").copied(),
            mem_available: meminfo.get("MemAvailable").copied(),
            swap_total,
            swap_used: swap_total.zip(swap_free).map(|(total, free)| total - free),
            cpu_time: cpu_time(self.proc.text("stat").as_deref()),
            cpus: (self.cpus)(),
        }
    }
}

/// A row that only holds a pid, to dedupe pids in a `ProcessTable`.
fn placeholder(pid: f64) -> crate::ProcessRow {
    crate::ProcessRow {
        pid,
        ppid: 0.0,
        comm: Default::default(),
        state: None,
        start_ticks: 0.0,
        cpu_ticks: 0.0,
        child_ticks: None,
        nice: 0.0,
        uid: None,
    }
}

/// `buffer.indexOf(needle, from)`.
fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|at| at + from)
}
