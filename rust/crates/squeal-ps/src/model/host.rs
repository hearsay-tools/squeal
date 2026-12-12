//! `host.ts` (spec 014 D6): the host over the window, Squeal's shares of it, and the capacity
//! pool: a permit is held while its holder keeps a write lock on it in `/proc/locks`.

use std::fs;

use squeal_json::Value;

use crate::js::{le, math_round};
use crate::model::path::join;
use crate::model::pids::{PidMap, PidSet};
use crate::model::reads::{names, pool_dirs};
use crate::model::types::PsPlaces;
use crate::types::{Access, HostReading, LockEntry, MemoryPressure};
use crate::{PsSource, ticks_to_ms};

use super::measure::Sample;

/// `PsHost`: the host's values at the window's end, and its busy CPU over the window.
#[derive(Debug, Clone, PartialEq)]
pub struct PsHost {
    pub load: Option<[f64; 3]>,
    pub cpus: f64,
    pub cpu_pressure: Option<f64>,
    pub memory_pressure: Option<MemoryPressure>,
    pub mem_total: Option<f64>,
    pub mem_available: Option<f64>,
    pub swap_total: Option<f64>,
    pub swap_used: Option<f64>,
    pub busy_cpu_pct: Option<f64>,
}

/// `PsPool`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsPool {
    pub slots: f64,
    /// `None` when a reading could not be read.
    pub held: Option<f64>,
    pub ceiling: f64,
}

/// A permit holder that is no daemon (`foreign-permit`), with the permit file.
#[derive(Debug, Clone, PartialEq)]
pub struct ForeignPermit {
    pub pid: f64,
    pub path: String,
}

/// `PoolReading`.
#[derive(Debug, Clone, PartialEq)]
pub struct PoolReading {
    pub pool: PsPool,
    /// Permits by daemon pid.
    pub permits: PidMap<f64>,
    pub foreign: Vec<ForeignPermit>,
}

/// `hostTotals`.
pub fn host_totals(first: &HostReading, second: &HostReading) -> PsHost {
    let busy = match (first.cpu_time, second.cpu_time) {
        (Some(a), Some(b)) => {
            let total = b.total - a.total;
            (!le(total, 0.0)).then(|| ((b.busy - a.busy) / total) * 100.0)
        }
        _ => None,
    };
    PsHost {
        load: second.load,
        cpus: second.cpus,
        cpu_pressure: second.cpu_pressure,
        memory_pressure: second.memory_pressure,
        mem_total: second.mem_total,
        mem_available: second.mem_available,
        swap_total: second.swap_total,
        swap_used: second.swap_used,
        busy_cpu_pct: busy,
    }
}

/// `cpuShare`: Squeal's CPU over the window as a percent of the host's busy CPU.
pub fn cpu_share(
    cpu_pct: Option<f64>,
    first: &Sample,
    second: &Sample,
    clock_ticks: f64,
) -> Option<f64> {
    let window_ms = second.at_ms - first.at_ms;
    let a = first.host.as_ref().and_then(|h| h.cpu_time)?;
    let b = second.host.as_ref().and_then(|h| h.cpu_time)?;
    let cpu_pct = cpu_pct?;
    if window_ms <= 0.0 {
        return None;
    }
    let busy_pct = (ticks_to_ms(b.busy - a.busy, clock_ticks) / window_ms) * 100.0;
    (!le(busy_pct, 0.0)).then(|| (cpu_pct / busy_pct) * 100.0)
}

/// `memoryShare`: Squeal's private memory as a percent of `MemTotal - MemAvailable`.
pub fn memory_share(private_bytes: Option<f64>, host: &PsHost) -> Option<f64> {
    let used = host.mem_total? - host.mem_available?;
    let private_bytes = private_bytes?;
    (!le(used, 0.0)).then(|| (private_bytes / used) * 100.0)
}

/// `/^(pool\.\d+|slow(\.\d+)?|group\.[A-Za-z0-9][A-Za-z0-9_-]*\.\d+)\.lock$/`; `repository`
/// leaves out `pool.<i>` (`REPOSITORY_PERMIT`).
fn is_permit(name: &str, repository: bool) -> bool {
    let Some(stem) = name.strip_suffix(".lock") else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(i) = stem.strip_prefix("pool.") {
        return !repository && digits(i);
    }
    if stem == "slow" {
        return true;
    }
    if let Some(i) = stem.strip_prefix("slow.") {
        return digits(i);
    }
    if let Some(rest) = stem.strip_prefix("group.") {
        let Some((name, i)) = rest.rsplit_once('.') else {
            return false;
        };
        let mut chars = name.chars();
        let first_ok = chars.next().is_some_and(|c| c.is_ascii_alphanumeric());
        return first_ok
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            && digits(i);
    }
    false
}

/// `readPool`: `readings` are the window's `/proc/locks` readings in order, `cpus` the host's
/// CPU count.
pub fn read_pool(
    source: &dyn PsSource,
    places: &PsPlaces,
    daemons: &PidSet,
    readings: &[Option<Vec<LockEntry>>],
    cpus: f64,
) -> PoolReading {
    let (slots, ceiling) = capacity_of(&places.user_config, cpus);
    let mut holders: Vec<(String, PidSet)> = Vec::new();
    for locks in readings {
        for (file, pids) in holders_of(locks.as_deref().unwrap_or(&[])) {
            match holders.iter_mut().find(|(f, _)| *f == file) {
                Some(entry) => entry.1 = pids,
                None => holders.push((file, pids)),
            }
        }
    }
    let mut held = 0.0;
    let mut permits: PidMap<f64> = PidMap::new();
    let mut foreign = Vec::new();
    for path in permit_files(places) {
        let Some(key) = source.file_key(std::path::Path::new(&path)) else {
            continue;
        };
        let Some((_, pids)) = holders.iter().find(|(f, _)| *f == key) else {
            continue;
        };
        held += 1.0;
        for pid in pids.to_vec() {
            if daemons.contains(pid) {
                let had = permits.get(pid).copied().unwrap_or(0.0);
                permits.insert(pid, had + 1.0);
            } else {
                foreign.push(ForeignPermit {
                    pid,
                    path: path.clone(),
                });
            }
        }
    }
    if readings.iter().any(Option::is_none) {
        return PoolReading {
            pool: PsPool {
                slots,
                held: None,
                ceiling,
            },
            permits: PidMap::new(),
            foreign,
        };
    }
    PoolReading {
        pool: PsPool {
            slots,
            held: Some(held),
            ceiling,
        },
        permits,
        foreign,
    }
}

/// `holdersOf`: the processes that hold each locked file, its held write locks only.
fn holders_of(locks: &[LockEntry]) -> Vec<(String, PidSet)> {
    let mut holders: Vec<(String, PidSet)> = Vec::new();
    for lock in locks {
        let Some(pid) = lock.pid else { continue };
        if lock.blocked || lock.access != Access::Write {
            continue;
        }
        match holders.iter_mut().find(|(f, _)| *f == lock.file) {
            Some((_, pids)) => {
                pids.insert(pid);
            }
            None => holders.push((lock.file.clone(), [pid].into_iter().collect())),
        }
    }
    holders
}

/// `DEFAULT_BACKGROUND_SHARE`.
pub const DEFAULT_BACKGROUND_SHARE: f64 = 0.75;

/// `backgroundCeiling`: `Math.round(share * cpus * 100) / 100`.
pub fn background_ceiling(share: f64, cpus: f64) -> f64 {
    math_round(share * cpus * 100.0) / 100.0
}

/// `defaultHostSlots`: `Math.max(1, cpus - 1)`.
pub fn default_host_slots(cpus: f64) -> f64 {
    let less = cpus - 1.0;
    if less.is_nan() {
        return f64::NAN;
    }
    if less > 1.0 { less } else { 1.0 }
}

fn number_of(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// `capacityOf`: `capacity.hostSlots` of the user config, else the CPUs less one, and the
/// background ceiling, through `loadConfigFile`'s rules: a file that is missing, unreadable, not
/// JSON or not an object is the defaults; a value of the wrong type keeps its default.
fn capacity_of(path: &str, cpus: f64) -> (f64, f64) {
    let mut slots = default_host_slots(cpus);
    let mut share = DEFAULT_BACKGROUND_SHARE;
    if let Ok(bytes) = fs::read(path)
        && let Ok(parsed) = squeal_json::parse(&String::from_utf8_lossy(&bytes))
        && let Some(capacity) = parsed.get("capacity").and_then(Value::as_object)
    {
        if let Some(n) = capacity.get("hostSlots").and_then(number_of)
            && n.is_finite()
            && n.trunc() == n
            && n > 0.0
        {
            slots = n;
        }
        if let Some(n) = capacity.get("backgroundShare").and_then(number_of)
            && n.is_finite()
            && (0.0..=1.0).contains(&n)
        {
            share = n;
        }
    }
    (slots, background_ceiling(share, cpus))
}

/// `isRepositorySlotDir`: `/^repo\.[0-9a-f]{16}$/` on the basename.
pub fn is_repository_slot_dir(dir: &str) -> bool {
    let name = crate::js::basename(dir);
    name.strip_prefix("repo.").is_some_and(|key| {
        key.len() == 16
            && key
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// `permitFiles`: the permit files of the pool's directories, then of each repository's slot
/// directory in them.
fn permit_files(places: &PsPlaces) -> Vec<String> {
    let mut files = Vec::new();
    for base in pool_dirs(places) {
        for name in names(&base) {
            if is_permit(&name, false) {
                files.push(join(&[&base, &name]));
            }
        }
        for name in names(&base) {
            let dir = join(&[&base, &name]);
            if is_repository_slot_dir(&dir) {
                for inner in names(&dir) {
                    if is_permit(&inner, true) {
                        files.push(join(&[&dir, &inner]));
                    }
                }
            }
        }
    }
    files
}
