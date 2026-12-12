//! What presence asks of the machine besides the store: a process's life, whether a pid is
//! reachable, and whether the daemon lock is free. Behind [`Probes`] so tests and the golden
//! cases supply them; [`System`] asks the machine.

use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;

use crate::js::{int32_and, string_to_number};

/// A process as `/proc/<pid>/stat` has it (`Life` in `src/core/daemon/terminate.ts`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Life {
    /// Its start time in clock ticks, `Number(field 22)`.
    pub start: f64,
    /// A zombie, or in the kernel's exit (`PF_EXITING`).
    pub dying: bool,
    /// Its leader exited: state `Z` or `X`.
    pub zombie: bool,
    /// State `T` or `t` (row 005-111).
    pub stopped: bool,
}

/// `PF_EXITING` in the stat line's flags.
const PF_EXITING: i32 = 0x4;

impl Life {
    /// `lifeOf`'s reading of a stat line: the fields after the last `)`.
    pub fn of_stat(text: &str) -> Life {
        let tail = match text.rfind(')') {
            Some(at) => text.get(at + 2..).unwrap_or(""),
            // `lastIndexOf` gives -1, so the slice starts at 1.
            None => text.get(1..).unwrap_or(""),
        };
        let fields: Vec<&str> = tail.split(' ').collect();
        let field = |i: usize| fields.get(i).map_or(f64::NAN, |f| string_to_number(f));
        let state = fields.first().copied().unwrap_or("");
        let zombie = state == "Z" || state == "X";
        Life {
            start: field(19),
            dying: zombie || int32_and(field(6), PF_EXITING) != 0,
            zombie,
            stopped: state == "T" || state == "t",
        }
    }
}

/// The machine as presence reads it.
pub trait Probes {
    /// `process.platform === "linux"`: start marks are checked through `/proc`.
    fn linux(&self) -> bool;
    /// `lifeOf(pid)`; `None` when its stat cannot be read.
    fn life(&self, pid: u64) -> Option<Life>;
    /// `process.kill(pid, 0)` succeeds or fails with `EPERM`.
    fn reaches(&self, pid: i32) -> bool;
    /// `lockFree` (`src/core/presence/marks.ts`): the lock database exists and `BEGIN EXCLUSIVE`
    /// on it succeeds, then rolls back. Touches no store (spec 032 D10).
    fn lock_free(&self, lock_file: &Path) -> bool;
}

/// The machine itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct System;

impl Probes for System {
    fn linux(&self) -> bool {
        cfg!(target_os = "linux")
    }

    fn life(&self, pid: u64) -> Option<Life> {
        let bytes = proc_stat(&pid.to_string()).ok()?;
        // Read as latin1: one char per byte.
        let text: String = bytes.iter().map(|&b| char::from(b)).collect();
        Some(Life::of_stat(&text))
    }

    fn reaches(&self, pid: i32) -> bool {
        crate::sys::reaches(pid)
    }

    fn lock_free(&self, lock_file: &Path) -> bool {
        lock_file.exists() && probe_lock(lock_file).is_ok()
    }
}

/// `/proc/<pid>/stat`'s bytes, `pid` as JavaScript writes the number: `lifeOf` and
/// `readProcStat` read it through `squeal-ps`'s `/proc` reader at the root `/` (row 032-18).
pub(crate) fn proc_stat(pid: &str) -> std::io::Result<Vec<u8>> {
    squeal_ps::ProcRoot::host().bytes(&format!("{pid}/stat"))
}

/// `acquireDaemonLock` then `release`: no busy timeout, exclusive locking mode, `BEGIN
/// EXCLUSIVE`, then `ROLLBACK` and close. Any failure, busy or not, is a lock not free.
fn probe_lock(lock_file: &Path) -> Result<(), rusqlite::Error> {
    let conn = Connection::open(lock_file)?;
    conn.busy_timeout(Duration::ZERO)?;
    conn.query_row("PRAGMA locking_mode = EXCLUSIVE", [], |_| Ok(()))?;
    conn.execute_batch("BEGIN EXCLUSIVE")?;
    conn.execute_batch("ROLLBACK")?;
    conn.close().map_err(|(_, e)| e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_stat_line_after_the_last_parenthesis() {
        let line = "42 (a) b)) S 1 42 42 0 -1 4194560 1 0 0 0 0 0 0 0 20 0 1 0 777 1 1";
        let life = Life::of_stat(line);
        assert_eq!(life.start, 777.0);
        assert!(!life.dying && !life.zombie && !life.stopped);
        let exiting = Life::of_stat("1 (x) R 1 1 1 0 -1 4194564 1 0 0 0 0 0 0 0 20 0 1 0 5 1");
        assert!(exiting.dying && !exiting.zombie);
        let zombie = Life::of_stat("1 (x) Z 1 1 1 0 -1 0 1 0 0 0 0 0 0 0 20 0 1 0 5 1");
        assert!(zombie.dying && zombie.zombie);
        assert!(Life::of_stat("1 (x) t 1 1 1 0 -1 0 1 0 0 0 0 0 0 0 20 0 1 0 5").stopped);
        assert!(Life::of_stat("garbage").start.is_nan());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_is_alive() {
        let life = System
            .life(u64::from(std::process::id()))
            .expect("own stat");
        assert!(!life.dying && !life.stopped && life.start > 0.0);
    }
}
