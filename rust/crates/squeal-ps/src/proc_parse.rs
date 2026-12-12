//! The text parsers of `proc.ts`, each over a file's decoded text: `#row`, `kilobytes`,
//! `pressure`, `cpuTime`, `bootTime`, `locks` and `unixListeners`' line patterns.

use std::collections::HashMap;
use std::sync::LazyLock;

use fancy_regex::Regex;
use squeal_json::JsString;
use squeal_keys::js::{is_js_whitespace, js_trim};

use crate::js::{is_integer, pattern, string_to_number};
use crate::types::{Access, CpuTimes, LockEntry, LockRange, ProcessRow, UnixListener};

/// `/^btime (\d+)$/m`.
static BTIME: LazyLock<Regex> = LazyLock::new(|| pattern(r"{BOL}btime ([0-9]+){EOL}"));
/// `/^(\w+):\s+(\d+) kB$/gm`.
static KILOBYTES: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"{BOL}([{W}]+):[{S}]+([0-9]+) kB{EOL}"));
/// `/^(\w+) avg10=([\d.]+)/gm`.
static PRESSURE: LazyLock<Regex> = LazyLock::new(|| pattern(r"{BOL}([{W}]+) avg10=([0-9.]+)"));
/// `/^cpu\s+(.*)$/m`.
static CPU: LazyLock<Regex> = LazyLock::new(|| pattern(r"{BOL}cpu[{S}]+({DOT}*){EOL}"));
/// `locks()`'s pattern, `/i`: `READ|WRITE`, the hex digits and `EOF` fold ASCII case.
static LOCK: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"\A[{S}]*[0-9]+:[{S}]+((?:->[{S}]*)+)?([^{S}]+)[{S}]+[^{S}]+[{S}]+",
        r"([Rr][Ee][Aa][Dd]|[Ww][Rr][Ii][Tt][Ee])[{S}]+(-?[0-9]+)[{S}]+",
        r"([0-9a-fA-F]+):([0-9a-fA-F]+):([0-9]+)[{S}]",
        r"(?:[{S}]*([0-9]+)[{S}]+([0-9]+|[Ee][Oo][Ff])(?![{W}]))?",
    ))
});
/// `unixListeners()`' pattern.
static LISTENER: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"\Au_[{W}]+[{S}]+LISTEN[{S}]+[0-9]+[{S}]+[0-9]+[{S}]+([^{S}]{DOT}*?)[{S}]+-?[0-9]+",
        r"[{S}]+\*[{S}]+[0-9]+(?![{W}])(?:{DOT}*?(?<![{W}])ino:([0-9]+)(?![{W}]))?",
    ))
});

fn group<'t>(caps: &fancy_regex::Captures<'t, str>, i: usize) -> Option<&'t str> {
    caps.get(i).map(|m| m.as_str())
}

/// `bootTime()`: `btime`'s seconds as milliseconds.
pub fn boot_time(stat: Option<&str>) -> Option<f64> {
    let caps = BTIME.captures(stat.unwrap_or("")).ok()??;
    Some(string_to_number(group(&caps, 1)?) * 1000.0)
}

/// `#row(pid)` over the stat text: fields counted after the last `)`, by UTF-16 index as
/// `slice` counts. `None` without the parentheses or with a field that is not an integer.
pub fn stat_row(pid: f64, text: &str, uid: impl FnOnce() -> Option<f64>) -> Option<ProcessRow> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let open = units.iter().position(|&u| u == u16::from(b'('))?;
    let close = units.iter().rposition(|&u| u == u16::from(b')'))?;
    if close < open {
        return None;
    }
    let rest = JsString::from_utf16(units.get(close + 2..).unwrap_or(&[]).to_vec());
    let fields = split_units(&rest, u16::from(b' '));
    let number = |i: usize| {
        fields
            .get(i)
            .map_or(f64::NAN, |f| string_to_number(&f.to_string_lossy()))
    };
    let [ppid, utime, stime, cutime, cstime, nice, start] = [1, 11, 12, 13, 14, 16, 19].map(number);
    if ![ppid, utime, stime, cutime, cstime, nice, start]
        .into_iter()
        .all(is_integer)
    {
        return None;
    }
    Some(ProcessRow {
        pid,
        ppid,
        comm: JsString::from_utf16(units[open + 1..close].to_vec()),
        state: fields.first().cloned(),
        start_ticks: start,
        cpu_ticks: utime + stime,
        child_ticks: Some(cutime + cstime),
        nice,
        uid: uid(),
    })
}

/// `text.split(sep)` over UTF-16 units: a field that is not well formed stays as it is.
fn split_units(text: &JsString, sep: u16) -> Vec<JsString> {
    let units: Vec<u16> = text.units().collect();
    units
        .split(|&u| u == sep)
        .map(|part| JsString::from_utf16(part.to_vec()))
        .collect()
}

/// `kilobytes(text)`: the `<name>: <n> kB` lines of `status` or `meminfo`, in bytes; a later
/// line of a name replaces an earlier one.
pub fn kilobytes(text: Option<&str>) -> HashMap<String, f64> {
    let mut values = HashMap::new();
    for caps in KILOBYTES.captures_iter(text.unwrap_or("")).flatten() {
        let name = group(&caps, 1).unwrap_or("").to_owned();
        values.insert(
            name,
            string_to_number(group(&caps, 2).unwrap_or("")) * 1024.0,
        );
    }
    values
}

/// `pressure(text)`: `avg10` of each line by its kind (`some`, `full`); `Number("1.2.3")` is
/// `NaN`, kept.
pub fn pressure(text: Option<&str>) -> HashMap<String, f64> {
    let mut values = HashMap::new();
    for caps in PRESSURE.captures_iter(text.unwrap_or("")).flatten() {
        let name = group(&caps, 1).unwrap_or("").to_owned();
        values.insert(name, string_to_number(group(&caps, 2).unwrap_or("")));
    }
    values
}

/// `cpuTime(text)`: the first `cpu` line's first eight numbers; busy is all but idle and I/O
/// wait.
pub fn cpu_time(text: Option<&str>) -> Option<CpuTimes> {
    let caps = CPU.captures(text.unwrap_or("")).ok()??;
    let line = group(&caps, 1)?;
    let ticks: Vec<f64> = split_whitespace_runs(js_trim(line))
        .take(8)
        .map(string_to_number)
        .collect();
    if ticks.len() < 5 || !ticks.iter().all(|t| t.is_finite()) {
        return None;
    }
    let total = ticks.iter().fold(0.0, |a, b| a + b);
    Some(CpuTimes {
        busy: total - ticks[3] - ticks[4],
        total,
    })
}

/// `text.split(/\s+/)` of a trimmed text: runs of whitespace are one separator, and `""` is one
/// empty field.
fn split_whitespace_runs(text: &str) -> impl Iterator<Item = &str> {
    let empty = text.is_empty();
    text.split(is_js_whitespace)
        .filter(move |piece| empty || !piece.is_empty())
}

/// `hex(BigInt("0x" + digits))`: no leading zeros, lowercase, at least two digits.
fn hex_text(digits: &str) -> String {
    let trimmed = digits.trim_start_matches('0').to_ascii_lowercase();
    format!("{trimmed:0>2}")
}

/// One line of `/proc/locks`; `None` when it does not match.
pub fn lock_line(line: &str) -> Option<LockEntry> {
    let caps = LOCK.captures(line).ok()??;
    let pid = string_to_number(group(&caps, 4)?);
    let range = group(&caps, 8).map(|start| LockRange {
        start: string_to_number(start),
        // `end === "EOF"` is exact: `eof`, which `/i` matched, is `Number("eof")`, `NaN`.
        end: match group(&caps, 9) {
            Some("EOF") => None,
            end => Some(string_to_number(end.unwrap_or(""))),
        },
    });
    Some(LockEntry {
        kind: group(&caps, 2)?.to_owned(),
        access: if group(&caps, 3)?.eq_ignore_ascii_case("WRITE") {
            Access::Write
        } else {
            Access::Read
        },
        pid: (pid > 0.0).then_some(pid),
        file: format!(
            "{}:{}:{}",
            hex_text(group(&caps, 5)?),
            hex_text(group(&caps, 6)?),
            group(&caps, 7)?
        ),
        blocked: group(&caps, 1).is_some(),
        range,
    })
}

/// What one line of `ss -xle` says.
pub enum ListenerLine {
    /// Not a listening unix socket.
    Other,
    Listener(UnixListener),
    /// Bound to a file and without its inode: `ss` read `/proc/net/unix`.
    NoInode,
    /// Abstract (`@`) or unbound (`*`): never has an inode.
    Unnamed,
}

pub fn listener_line(line: &str) -> ListenerLine {
    let Some(caps) = LISTENER.captures(line).ok().flatten() else {
        return ListenerLine::Other;
    };
    if let Some(inode) = group(&caps, 2) {
        return ListenerLine::Listener(UnixListener {
            file_inode: string_to_number(inode),
        });
    }
    let name = group(&caps, 1).unwrap_or("");
    if name != "*" && !name.starts_with('@') {
        ListenerLine::NoInode
    } else {
        ListenerLine::Unnamed
    }
}
