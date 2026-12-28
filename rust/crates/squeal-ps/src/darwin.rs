//! `createDarwinSource({ run, os, now })` (`src/core/ps/darwin.ts`): the macOS source, from
//! `ps`, `vm_stat`, `sysctl` and the `node:os` reads. Each process table is one `ps`; a
//! process's arguments and RSS are those of the last one, so no read spawns per process. It
//! reads no marks or global locks. Only native candidates need a descriptor probe.

#[path = "darwin_lifetime.rs"]
mod lifetime;

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

use crate::darwin_os::DarwinOs;
use crate::darwin_parse::{CLOCK_TICKS, cpu_time, ps_fields, swap_usage, ticks_of, used_memory};
use crate::date::{Zone, local_time_ms};
use crate::js::{basename, math_round, max_zero};
use crate::run::{CommandRunner, run_command, table_command};
use crate::table::key;
use crate::types::{
    HostReading, LockEntry, MemoryKind, ProcessMemory, ProcessRow, PsPlatform, TableError,
    UnixListener,
};
use crate::{ProcessTable, PsSource};

/// `env -u LC_ALL LC_TIME=C ps ...`: `lstart` prints `%c` as `Tue Oct 21 10:23:45 2026` in any
/// locale; `uid=` keeps another user's daemons apart.
const PS: [&str; 7] = [
    "-u",
    "LC_ALL",
    "LC_TIME=C",
    "ps",
    "-axww",
    "-o",
    "pid=,ppid=,pgid=,uid=,nice=,time=,rss=,lstart=,command=",
];

/// One row of a `ps` read with what `cmdline` and `memory` give of it.
#[derive(Debug, Clone)]
struct PsLine {
    row: ProcessRow,
    args: Option<Vec<String>>,
    rss_bytes: f64,
}

/// The macOS source.
pub struct DarwinSource {
    injected: Option<CommandRunner>,
    os: Box<dyn DarwinOs>,
    zone: Box<dyn Zone>,
    /// Read once, so a process's start ticks are the same in every read.
    boot: Option<f64>,
    /// The last table read, by pid in `ps` order (a later line of a pid replaces it in place).
    last: RefCell<Vec<PsLine>>,
}

impl DarwinSource {
    /// `createDarwinSource({ run, os, now })`, with the zone `lstart` is printed in.
    pub fn new(
        run: impl Fn(&str, &[&str]) -> Option<String> + 'static,
        os: impl DarwinOs + 'static,
        now: f64,
        zone: impl Zone + 'static,
    ) -> Self {
        Self::with_runner(Some(Box::new(run)), os, now, zone)
    }

    fn with_runner(
        injected: Option<CommandRunner>,
        os: impl DarwinOs + 'static,
        now: f64,
        zone: impl Zone + 'static,
    ) -> Self {
        let boot = now - os.uptime() * 1000.0;
        Self {
            injected,
            os: Box::new(os),
            zone: Box::new(zone),
            // To the second, as `kern.boottime` and `lstart` count.
            boot: boot.is_finite().then(|| (boot / 1000.0).floor() * 1000.0),
            last: RefCell::new(Vec::new()),
        }
    }

    /// The machine's source: `ps` through the bounded collector, libuv's reads, the clock now
    /// and the local zone.
    #[cfg(target_os = "macos")]
    pub fn host() -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(f64::NAN, |d| d.as_millis() as f64);
        Self::with_runner(None, crate::MacOs, now, crate::LocalZone)
    }

    /// `#read()`: rows in `ps` order; a line that does not parse is left out.
    fn read(&self, sample: u8) -> Result<Vec<PsLine>, TableError> {
        let output = match &self.injected {
            Some(run) => run("env", &PS).ok_or(TableError)?,
            None => table_command(sample, "env", &PS).map_err(|why| {
                // Keep TableError's contract text. Only the live read has collector details.
                let _ = writeln!(std::io::stderr(), "squeal ps: {why}");
                TableError
            })?,
        };
        let mut lines: Vec<PsLine> = Vec::new();
        let mut index = HashMap::new();
        for text in output.split('\n') {
            let Some(line) = self.line(text) else {
                continue;
            };
            match index.get(&key(line.row.pid)) {
                Some(&at) => lines[at] = line,
                None => {
                    index.insert(key(line.row.pid), lines.len());
                    lines.push(line);
                }
            }
        }
        Ok(lines)
    }

    fn line(&self, text: &str) -> Option<PsLine> {
        let f = ps_fields(text)?;
        let cpu_ticks = ticks_of(f.time);
        let start = self.local_time(f.year, f.month, f.day, f.hms);
        let (cpu_ticks, start) = (cpu_ticks?, start?);
        // `command` joins the arguments with spaces: one that holds a space reads as two.
        let args: Option<Vec<String>> =
            (!f.command.is_empty()).then(|| f.command.split(' ').map(str::to_owned).collect());
        let first = args
            .as_ref()
            .and_then(|a| a.first())
            .map_or("", String::as_str);
        Some(PsLine {
            row: ProcessRow {
                pid: f.pid,
                ppid: f.ppid,
                comm: basename(first).into(),
                state: None,
                start_ticks: math_round(
                    ((start - self.boot.unwrap_or(0.0)) * CLOCK_TICKS) / 1000.0,
                ),
                cpu_ticks,
                // `time=` is the process's own; `-S`, which adds the children's, would hide it.
                child_ticks: None,
                nice: f.nice,
                uid: Some(f.uid),
            },
            args,
            rss_bytes: f.rss * 1024.0,
        })
    }

    /// `localTime(year, month, day, time)`: `None` for no such month or day.
    fn local_time(&self, year: f64, month: f64, day: f64, hms: [f64; 3]) -> Option<f64> {
        if month < 0.0 {
            return None;
        }
        let (epoch, local_day, local_month) = local_time_ms(
            self.zone.as_ref(),
            [year, month, day, hms[0], hms[1], hms[2]],
        );
        (local_day == day && local_month == month).then_some(epoch)
    }

    fn open_files(&self, pid: f64) -> Option<String> {
        let run = self.injected.as_deref().unwrap_or(&run_command);
        run(
            "/usr/sbin/lsof",
            &["-nP", "-p", &squeal_json::number(pid), "-Fftn"],
        )
    }

    fn last_line<T>(&self, pid: f64, read: impl FnOnce(&PsLine) -> T) -> Option<T> {
        self.last
            .borrow()
            .iter()
            .find(|l| same_key(l.row.pid, pid))
            .map(read)
    }
}

/// `SameValueZero`, as a `Map` compares keys.
fn same_key(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

impl PsSource for DarwinSource {
    fn platform(&self) -> PsPlatform {
        PsPlatform::Darwin
    }

    fn memory_kind(&self) -> MemoryKind {
        MemoryKind::Rss
    }

    fn reads_marks(&self) -> bool {
        false
    }

    fn clock_ticks(&self) -> f64 {
        CLOCK_TICKS
    }

    fn boot_time(&self) -> Option<f64> {
        self.boot
    }

    fn process_table(
        &self,
        pids: Option<&[f64]>,
        since: Option<&ProcessTable>,
    ) -> Result<ProcessTable, TableError> {
        if pids.is_some_and(<[f64]>::is_empty) && since.is_none() {
            return Ok(ProcessTable::new());
        }
        // The window opens with all PIDs and closes with the followed set.
        let lines = self.read(if pids.is_none() { 1 } else { 2 })?;
        let table = lines
            .iter()
            .filter(|line| {
                let pid = line.row.pid;
                pids.is_none_or(|p| p.iter().any(|&w| same_key(w, pid)))
                    || since.is_some_and(|since| !since.contains(pid))
            })
            .map(|line| line.row.clone())
            .collect();
        *self.last.borrow_mut() = lines;
        Ok(table)
    }

    fn cmdline(&self, pid: f64) -> Option<Vec<String>> {
        self.last_line(pid, |line| line.args.clone()).flatten()
    }

    fn mark_of(&self, _pid: f64) -> Option<String> {
        None
    }

    fn memory(&self, pid: f64) -> Option<ProcessMemory> {
        self.last_line(pid, |line| ProcessMemory {
            bytes: line.rss_bytes,
            swap_bytes: None,
        })
    }

    fn fds(&self, _pid: f64) -> Option<Vec<String>> {
        None
    }

    /// No lock can be read here. The daemon closes a worktree lock that it does not get, so an
    /// open one counts as held.
    fn open_locks(
        &self,
        pid: f64,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Option<Vec<(String, Option<bool>)>> {
        let paths = lifetime::paths(&self.open_files(pid)?).into_iter();
        let paths = paths.filter(|p| wanted(p));
        Some(paths.map(|p| (p, Some(true))).collect())
    }

    fn lifetime_lock_path(&self, pid: f64) -> Option<std::path::PathBuf> {
        lifetime::lock_path(&self.open_files(pid)?)
    }

    fn lifetime_lock_held(&self, pid: f64, path: &Path) -> Option<bool> {
        lifetime::held(&self.open_files(pid)?, path)
    }

    fn locks(&self) -> Option<Vec<LockEntry>> {
        None
    }

    fn file_key(&self, _path: &Path) -> Option<String> {
        None
    }

    fn unix_listeners(&self) -> Option<Vec<UnixListener>> {
        None
    }

    fn pid_namespace(&self) -> Option<String> {
        None
    }

    fn host(&self) -> HostReading {
        let load = self.os.loadavg();
        let mem_total = self.os.totalmem();
        let run = self.injected.as_deref().unwrap_or(&run_command);
        let used = used_memory(run("vm_stat", &[]).as_deref());
        let swap = swap_usage(run("sysctl", &["-n", "vm.swapusage"]).as_deref());
        HostReading {
            load: (load.len() == 3 && load.iter().all(|x| x.is_finite()))
                .then(|| [load[0], load[1], load[2]]),
            cpu_pressure: None,
            memory_pressure: None,
            mem_total: Some(mem_total),
            mem_available: used.map(|used| max_zero(mem_total - used)),
            swap_total: swap.map(|s| s.0),
            swap_used: swap.map(|s| s.1),
            cpu_time: cpu_time(&self.os.cpus()),
            cpus: self.os.available_parallelism(),
        }
    }
}
