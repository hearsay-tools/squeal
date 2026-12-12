//! `test/contracts/ps-snapshot/ps-snapshot.jsonl` (row 032-23): what TypeScript's `psCommand`
//! prints and exits with over fixture hosts, its header and its source wrappers.

#[cfg(test)]
mod eager;
pub mod host;

use std::fs;
use std::path::Path;

use squeal_json::Value;
use squeal_ps::{
    HostReading, LockEntry, MemoryKind, ProcessMemory, ProcessTable, PsPlatform, PsSource,
    TableError, UnixListener,
};

/// The cases, the header checked.
pub fn golden() -> Vec<Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/contracts/ps-snapshot/ps-snapshot.jsonl"
    );
    let text = fs::read_to_string(path).expect("ps-snapshot.jsonl");
    let mut lines = text
        .lines()
        .map(|line| squeal_json::parse(line).expect("a JSON line"));
    let header = lines.next().expect("a header");
    assert_eq!(header["contract"], "squeal-ps-snapshot");
    lines.collect()
}

/// `tableFails` (`host.ts`): a source whose process table cannot be read.
pub struct TableFails(pub Box<dyn PsSource>);

impl PsSource for TableFails {
    fn platform(&self) -> PsPlatform {
        self.0.platform()
    }
    fn memory_kind(&self) -> MemoryKind {
        self.0.memory_kind()
    }
    fn reads_marks(&self) -> bool {
        self.0.reads_marks()
    }
    fn clock_ticks(&self) -> f64 {
        self.0.clock_ticks()
    }
    fn boot_time(&self) -> Option<f64> {
        self.0.boot_time()
    }
    fn process_table(
        &self,
        _pids: Option<&[f64]>,
        _since: Option<&ProcessTable>,
    ) -> Result<ProcessTable, TableError> {
        Err(TableError)
    }
    fn cmdline(&self, pid: f64) -> Option<Vec<String>> {
        self.0.cmdline(pid)
    }
    fn mark_of(&self, pid: f64) -> Option<String> {
        self.0.mark_of(pid)
    }
    fn memory(&self, pid: f64) -> Option<ProcessMemory> {
        self.0.memory(pid)
    }
    fn fds(&self, pid: f64) -> Option<Vec<String>> {
        self.0.fds(pid)
    }
    fn locks(&self) -> Option<Vec<LockEntry>> {
        self.0.locks()
    }
    fn file_key(&self, path: &Path) -> Option<String> {
        self.0.file_key(path)
    }
    fn unix_listeners(&self) -> Option<Vec<UnixListener>> {
        self.0.unix_listeners()
    }
    fn pid_namespace(&self) -> Option<String> {
        self.0.pid_namespace()
    }
    fn host(&self) -> HostReading {
        self.0.host()
    }
}
