//! `createProcSource({ root, availableParallelism, run })` (`src/core/ps/proc.ts`): the Linux
//! source. It reads `/proc` under its root, which tests replace with a fixture tree, and runs
//! only `ss -xle`. A file that cannot be read is a process that left, another user's or one
//! this kernel does not have: it reads as `None`.

use std::path::Path;

use crate::js::{number_text, string_to_number};
use crate::proc_parse::{
    ListenerLine, boot_time, cpu_time, kilobytes, listener_line, lock_line, pressure, stat_row,
};
use crate::root::ProcRoot;
use crate::run::{CommandRunner, run_command};
use crate::types::{
    HostReading, LockEntry, MemoryKind, MemoryPressure, ProcessMemory, PsPlatform, TableError,
    UnixListener,
};
use crate::{ProcessTable, PsSource};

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

    fn locks(&self) -> Option<Vec<LockEntry>> {
        let text = self.proc.text("locks")?;
        Some(text.split('\n').filter_map(lock_line).collect())
    }

    fn file_key(&self, path: &Path) -> Option<String> {
        file_key(path)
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

/// `fileKey(path)`: `statSync(path)`'s device as glibc's `major` and `minor` split it, in hex,
/// and its inode: the key `/proc/locks` names the file by.
#[cfg(unix)]
pub fn file_key(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok()?;
    Some(device_key(meta.dev(), meta.ino()))
}

#[cfg(not(unix))]
pub fn file_key(_path: &Path) -> Option<String> {
    None
}

/// glibc's `major` and `minor` (`sys/sysmacros.h`) of `dev`, as `fileKey` computes them.
pub fn device_key(dev: u64, ino: u64) -> String {
    let major = ((dev & 0xfff00) >> 8) | ((dev & 0xffff_f000_0000_0000) >> 32);
    let minor = (dev & 0xff) | ((dev & 0xfff_fff0_0000) >> 12);
    format!("{major:02x}:{minor:02x}:{ino}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_key_splits_as_glibc() {
        // makedev(0x103, 2) and makedev(0, 0x2c): `/proc/locks` prints the device in hex.
        assert_eq!(device_key(0x1_0302, 537_238_177), "103:02:537238177");
        assert_eq!(device_key(0x2c, 1234), "00:2c:1234");
        // glibc's `makedev`, majors and minors past 12 and 8 bits included.
        let makedev = |major: u64, minor: u64| {
            ((major & 0xfff) << 8)
                | ((major & 0xffff_f000) << 32)
                | (minor & 0xff)
                | ((minor & 0xffff_ff00) << 12)
        };
        for (major, minor) in [
            (0, 0),
            (8, 1),
            (0xabc, 0x45),
            (0x12_3abc, 0x678_9a45),
            (u32::MAX as u64, u32::MAX as u64),
        ] {
            let want = format!("{major:02x}:{minor:02x}:7");
            assert_eq!(device_key(makedev(major, minor), 7), want);
        }
    }
}
