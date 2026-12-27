//! A recorded harness process's liveness (`src/core/delivery/harness-process.ts`):
//! `pidNamespace`, `readProcStat` and `harnessGone`, and `pidRuns`
//! (`src/core/status/slot-holders.ts`).

use std::io;

use squeal_json::Value;

use super::{HarnessProcess, ProcRoot};
use crate::js::string_to_number;
use crate::probes::proc_stat;

/// `pidNamespace()`: the link `/proc/self/ns/pid` names, `pid:[4026531836]`; `None` without
/// `/proc`.
pub fn pid_namespace() -> Option<String> {
    // Node decodes the link as UTF-8; invalid bytes become U+FFFD.
    ProcRoot::host().pid_namespace()
}

/// The file of this program. Linux names it without links. macOS names it as it
/// was started, so by `current/bin/squeal` a daemon would never see that another
/// version was chosen (`launch::selected`).
pub fn program() -> io::Result<std::path::PathBuf> {
    let exe = std::env::current_exe()?;
    if cfg!(target_os = "macos") {
        return Ok(exe.canonicalize().unwrap_or(exe));
    }
    Ok(exe)
}

/// The fields of `/proc/<pid>/stat` `harnessGone` reads (`ProcStat`).
#[derive(Debug, Clone, PartialEq)]
pub struct ProcStat {
    /// Field 3: `R`, `S`, `Z`, ...; empty when the line has none.
    pub state: String,
    /// Field 22, clock ticks after boot: an integer.
    pub start_time: f64,
}

/// `readProcStat(pid)`, `pid` as JavaScript writes the number: `Ok(None)` when the stat file does
/// not exist (`ENOENT`), an error on any other failure to read, and on a line without its
/// parentheses or with a parent pid or start time that is not an integer.
pub fn read_proc_stat(pid: &str) -> io::Result<Option<ProcStat>> {
    let bytes = match proc_stat(pid) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    // `readFileSync(.., "utf8")`: invalid bytes become U+FFFD, never a parenthesis.
    let text = String::from_utf8_lossy(&bytes);
    parse_stat(&text)
        .map(Some)
        .ok_or_else(|| io::Error::other(format!("unreadable /proc/{pid}/stat")))
}

/// `readProcStat`'s parse: the fields after the last `)`, split on single spaces.
fn parse_stat(text: &str) -> Option<ProcStat> {
    let open = text.find('(')?;
    let close = text.rfind(')').filter(|&close| close >= open)?;
    // `text.slice(close + 2)`: past the `)` and the one character after it.
    let mut after = text[close + 1..].chars();
    after.next();
    let rest: Vec<&str> = after.as_str().split(' ').collect();
    let field = |i: usize| rest.get(i).map_or(f64::NAN, |f| string_to_number(f));
    let (ppid, start_time) = (field(1), field(19));
    if !is_integer(ppid) || !is_integer(start_time) {
        return None;
    }
    Some(ProcStat {
        state: rest[0].to_owned(),
        start_time,
    })
}

/// `Number.isInteger`.
fn is_integer(x: f64) -> bool {
    x.is_finite() && x.trunc() == x
}

/// `harnessGone(harness, namespace)`: the process is surely gone, its stat file missing, its
/// start time another (the pid was reused) or a zombie's. In another pid namespace than
/// `namespace`, without one, or when its stat cannot be read, it is not known to be gone.
pub fn harness_gone(harness: &HarnessProcess, namespace: Option<&str>) -> bool {
    harness_alive(harness, namespace).unwrap_or(None) == Some(false)
}

/// `harnessAlive(harness, namespace, readProcStat)`; `Err` where `readProcStat` throws.
fn harness_alive(harness: &HarnessProcess, namespace: Option<&str>) -> io::Result<Option<bool>> {
    let record = &harness.record;
    let same = match (namespace, record["pidNamespace"].as_js_str()) {
        (Some(ours), Some(recorded)) => *recorded == *ours,
        _ => false,
    };
    if !same {
        return Ok(None);
    }
    // The recorded pid as JavaScript writes it into the path: `1.5` names no process.
    let Some(pid) = number(&record["pid"]) else {
        return Ok(None);
    };
    let Some(stat) = read_proc_stat(&squeal_json::number(pid))? else {
        return Ok(Some(false));
    };
    let started = number(&record["startTime"]) == Some(stat.start_time);
    Ok(Some(started && stat.state != "Z"))
}

/// `typeof x === "number"`.
fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// `pidRuns(pid)`: `process.kill(pid, 0)` succeeds or is refused (`EPERM`). A pid outside
/// 32-bit integers makes Node throw `ERR_INVALID_ARG_TYPE`: not running.
pub fn pid_runs(pid: i64) -> bool {
    i32::try_from(pid).is_ok_and(crate::sys::reaches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_stat_line_as_read_proc_stat_does() {
        let line = "42 (a) b)) S 1 42 42 0 -1 4194560 1 0 0 0 0 0 0 0 20 0 1 0 777 1 1";
        let stat = parse_stat(line).expect("a stat");
        assert_eq!(stat.state, "S");
        assert_eq!(stat.start_time, 777.0);
        // No parentheses, a close before the open, a fractional or missing field: unreadable.
        assert!(parse_stat("42 a S 1").is_none());
        assert!(parse_stat(") (x").is_none());
        assert!(parse_stat("1 (x) S 1.5 1 1 0 -1 0 1 0 0 0 0 0 0 0 20 0 1 0 5").is_none());
        assert!(parse_stat("1 (x) S 1 1 1").is_none());
        // `Number("")` is 0: an empty field is an integer.
        let empty = "1 (x)  1 1 1 0 -1 0 1 0 0 0 0 0 0 0 20 0 1 0 ";
        assert_eq!(parse_stat(empty).map(|s| s.start_time), Some(0.0));
    }

    #[test]
    fn a_pid_past_32_bits_does_not_run() {
        assert!(!pid_runs(i64::from(i32::MAX) + 1));
        assert!(!pid_runs(i64::from(i32::MIN) - 1));
        assert!(pid_runs(i64::from(std::process::id())) || cfg!(not(unix)));
    }
}
