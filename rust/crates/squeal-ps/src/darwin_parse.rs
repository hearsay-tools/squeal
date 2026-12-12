//! The text parsers of `darwin.ts`: a `ps` line (`ROW`), `ticksOf`, `usedMemory`, `swapUsage`
//! and `cpuTime`.

use std::collections::HashMap;
use std::sync::LazyLock;

use fancy_regex::Regex;

use crate::darwin_os::CpuMs;
use crate::js::{pattern, string_to_number};
use crate::types::CpuTimes;

/// `time=` prints hundredths of a second.
pub const CLOCK_TICKS: f64 = 100.0;

/// `ROW`: `pid ppid pgid uid nice time rss lstart command`; the pgid is read past.
static ROW: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"\A[{S}]*([0-9]+)[{S}]+([0-9]+)[{S}]+[0-9]+[{S}]+([0-9]+)[{S}]+(-?[0-9]+)[{S}]+",
        r"([^{S}]+)[{S}]+([0-9]+)[{S}]+[A-Z][a-z]{2}[{S}]+([A-Z][a-z]{2})[{S}]+([0-9]{1,2})",
        r"[{S}]+([0-9]{2}):([0-9]{2}):([0-9]{2})[{S}]+([0-9]{4})(?:[{S}]+({DOT}*))?\z",
    ))
});
/// `TIME`: `M:SS.cc` on macOS, minutes past 59 included; `[[DD-]HH:]MM:SS` elsewhere.
static TIME: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"\A(?:([0-9]+)-)?(?:([0-9]+):)?([0-9]+):([0-9]{2})(?:\.([0-9]+))?\z")
});
static PAGE_SIZE: LazyLock<Regex> = LazyLock::new(|| pattern(r"page size of ([0-9]+) bytes"));
/// `/^([^:\n]+):\s+(\d+)\.$/gm`.
static PAGES: LazyLock<Regex> = LazyLock::new(|| pattern(r"{BOL}([^:\n]+):[{S}]+([0-9]+)\.{EOL}"));
static SWAP_TOTAL: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?<![{W}])total = ([0-9.]+)([KMG])"));
static SWAP_USED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?<![{W}])used = ([0-9.]+)([KMG])"));

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// The fields of one `ps` line, as `#line` destructures its match.
pub struct PsFields<'t> {
    pub pid: f64,
    pub ppid: f64,
    pub uid: f64,
    pub nice: f64,
    pub time: &'t str,
    pub rss: f64,
    /// `MONTHS.indexOf(month)`: `-1` for no such month.
    pub month: f64,
    pub day: f64,
    pub hms: [f64; 3],
    pub year: f64,
    /// `""` when the line has none.
    pub command: &'t str,
}

/// `ROW.exec(text)`; `None` when the line does not match.
pub fn ps_fields(text: &str) -> Option<PsFields<'_>> {
    let caps = ROW.captures(text).ok()??;
    let text_of = |i: usize| caps.get(i).map_or("", |m| m.as_str());
    let number = |i: usize| string_to_number(text_of(i));
    let month = text_of(7);
    Some(PsFields {
        pid: number(1),
        ppid: number(2),
        uid: number(3),
        nice: number(4),
        time: text_of(5),
        rss: number(6),
        month: MONTHS
            .iter()
            .position(|m| *m == month)
            .map_or(-1.0, |i| i as f64),
        day: number(8),
        hms: [number(9), number(10), number(11)],
        year: number(12),
        command: text_of(13),
    })
}

/// `ticksOf(time)`: CPU time in hundredths of a second; `None` for `-` or anything else.
pub fn ticks_of(time: &str) -> Option<f64> {
    let caps = TIME.captures(time).ok()??;
    let number =
        |i: usize, default: &str| string_to_number(caps.get(i).map_or(default, |m| m.as_str()));
    let (days, hours, minutes, seconds) = (
        number(1, "0"),
        number(2, "0"),
        number(3, "0"),
        number(4, "0"),
    );
    let fraction = caps.get(5).map_or("0", |m| m.as_str());
    let total = ((days * 24.0 + hours) * 60.0 + minutes) * 60.0 + seconds;
    let part = string_to_number(&format!("0.{fraction}"));
    Some(total * CLOCK_TICKS + crate::js::math_round(part * CLOCK_TICKS))
}

/// `usedMemory(text)`: Activity Monitor's used memory, app (anonymous less purgeable), wired
/// and compressed pages, in bytes.
pub fn used_memory(text: Option<&str>) -> Option<f64> {
    let text = text.unwrap_or("");
    let page_size = PAGE_SIZE
        .captures(text)
        .ok()
        .flatten()
        .and_then(|caps| caps.get(1).map(|m| m.as_str().to_owned()));
    let mut pages = HashMap::new();
    for caps in PAGES.captures_iter(text).flatten() {
        let name = caps.get(1).map_or("", |m| m.as_str()).to_owned();
        pages.insert(
            name,
            string_to_number(caps.get(2).map_or("", |m| m.as_str())),
        );
    }
    let count = |name: &str| pages.get(name).copied();
    let anonymous = count("Anonymous pages");
    let purgeable = count("Pages purgeable");
    let wired = count("Pages wired down");
    let compressed = count("Pages occupied by compressor");
    let page_size = page_size?;
    let (anonymous, purgeable, wired, compressed) = (anonymous?, purgeable?, wired?, compressed?);
    Some((anonymous - purgeable + wired + compressed) * string_to_number(&page_size))
}

/// `swapUsage(text)`: `total = 2048.00M  used = 1385.25M ...`, in bytes.
pub fn swap_usage(text: Option<&str>) -> Option<(f64, f64)> {
    let text = text.unwrap_or("");
    let bytes = |re: &Regex| {
        let caps = re.captures(text).ok()??;
        let unit = caps.get(2).map_or("", |m| m.as_str());
        let power = "KMG".find(unit).map_or(0, |i| i as i32 + 1);
        Some(string_to_number(caps.get(1).map_or("", |m| m.as_str())) * 1024f64.powi(power))
    };
    let total = bytes(&SWAP_TOTAL);
    let used = bytes(&SWAP_USED);
    total.zip(used)
}

/// `cpuTime(cpus)`: every CPU's times summed, in clock ticks.
pub fn cpu_time(cpus: &[CpuMs]) -> Option<CpuTimes> {
    if cpus.is_empty() {
        return None;
    }
    let mut busy = 0.0;
    let mut total = 0.0;
    for t in cpus {
        busy += t.user + t.nice + t.sys + t.irq;
        total += t.user + t.nice + t.sys + t.irq + t.idle;
    }
    Some(CpuTimes {
        busy: (busy * CLOCK_TICKS) / 1000.0,
        total: (total * CLOCK_TICKS) / 1000.0,
    })
}
