//! The marks beside a worktree's daemon lock (`src/core/presence/marks.ts`): the start mark a
//! daemon writes while it holds the lock and is not registered, the spawn mark a hook writes,
//! and `squeal stop`'s mark. Each is read at its first use only, and none takes a lock.

use std::cell::OnceCell;
use std::fs;
use std::path::{Path, PathBuf};

use squeal_json::Value;

use crate::DAEMON_START_GRACE_MS;
use crate::probes::Probes;

/// The daemon lock file of `worktree_id` under `common_dir` (`lockFileFor`).
pub fn lock_file_for(common_dir: &str, worktree_id: &str) -> PathBuf {
    crate::paths::node_join(
        Path::new(common_dir),
        &["squeal", "locks", &format!("{worktree_id}.sqlite")],
    )
}

/// `<lockFile><suffix>`: `.starting`, `.spawned` or `.stopped`.
pub fn mark_for(lock_file: &Path, suffix: &str) -> PathBuf {
    let mut path = lock_file.as_os_str().to_owned();
    path.push(suffix);
    PathBuf::from(path)
}

/// A mark's JSON as `JSON.parse(readFileSync(path, "utf8"))` gives it; `None` when it cannot be
/// read or parsed.
pub(crate) fn read_json(path: &Path) -> Option<Value> {
    let bytes = fs::read(path).ok()?;
    squeal_json::parse(&String::from_utf8_lossy(&bytes)).ok()
}

/// `isRecord`'s object.
pub(crate) fn record(value: &Value) -> Option<&squeal_json::Object> {
    value.as_object()
}

/// A number, as `typeof x === "number"` admits one.
pub(crate) fn number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// The live process a start mark names, when the mark was written, and whether it is stopped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkedStart {
    pub since: f64,
    pub stopped: bool,
}

/// How a daemon starts by the marks (`DaemonStart`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DaemonStart {
    /// A live process holds the lock and marked its start; `stopped`, that process is stopped.
    Locked { since: f64, stopped: bool },
    /// A hook spawned one within the grace, and no heartbeat came since.
    Spawned { since: f64 },
}

/// The marks beside one lock file at one reading (`LockMarks`).
pub struct LockMarks<'a> {
    lock_file: PathBuf,
    now: f64,
    probes: &'a dyn Probes,
    start: OnceCell<Option<MarkedStart>>,
    spawned_at: OnceCell<Option<f64>>,
}

impl<'a> LockMarks<'a> {
    pub fn new(lock_file: PathBuf, now: f64, probes: &'a dyn Probes) -> Self {
        Self {
            lock_file,
            now,
            probes,
            start: OnceCell::new(),
            spawned_at: OnceCell::new(),
        }
    }

    /// The start mark's live process (`LockMarks.start`).
    pub fn start(&self) -> Option<MarkedStart> {
        *self.start.get_or_init(|| {
            let pid = self.marked_pid()?;
            let since = written_at(&mark_for(&self.lock_file, ".starting"), self.now);
            let stopped = self.probes.linux() && self.probes.life(pid).is_some_and(|l| l.stopped);
            Some(MarkedStart { since, stopped })
        })
    }

    /// The spawn mark's time (`spawnedAt`).
    pub fn spawned_at(&self) -> Option<f64> {
        *self.spawned_at.get_or_init(|| {
            let mark = read_json(&mark_for(&self.lock_file, ".spawned"))?;
            number(record(&mark)?.get("at")).filter(|at| at.is_finite())
        })
    }

    /// `markedPid`: on Linux a process with the mark's pid and start time that is not dying,
    /// elsewhere one `kill(pid, 0)` reaches.
    fn marked_pid(&self) -> Option<u64> {
        let mark = read_json(&mark_for(&self.lock_file, ".starting"))?;
        let mark = record(&mark)?;
        let pid = number(mark.get("pid"))?;
        if pid.fract() != 0.0 || !pid.is_finite() || pid <= 0.0 {
            return None;
        }
        if self.probes.linux() {
            // A pid past `u64` names no `/proc` entry (JavaScript would print it `1e+21`).
            if pid >= 18_446_744_073_709_551_616.0 {
                return None;
            }
            let pid = pid as u64;
            let life = self.probes.life(pid)?;
            let start_time = number(mark.get("startTime"));
            return (!life.dying && start_time == Some(life.start)).then_some(pid);
        }
        // `process.kill` refuses a pid that is no 32-bit integer, which reads as gone.
        if pid > f64::from(i32::MAX) {
            return None;
        }
        self.probes.reaches(pid as i32).then_some(pid as u64)
    }
}

/// `startOf`: a locked start first, else a spawn within the grace of `now` that no heartbeat
/// (`heartbeat_at`) followed.
pub fn start_of(marks: &LockMarks<'_>, now: f64, heartbeat_at: Option<f64>) -> Option<DaemonStart> {
    if let Some(MarkedStart { since, stopped }) = marks.start() {
        return Some(DaemonStart::Locked { since, stopped });
    }
    let at = marks.spawned_at()?;
    if (now - at).abs() > DAEMON_START_GRACE_MS {
        return None;
    }
    match heartbeat_at {
        Some(heartbeat) if heartbeat >= at => None,
        _ => Some(DaemonStart::Spawned { since: at }),
    }
}

/// `squeal stop`'s mark (`StopMark`); its tree is not read by status.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StopMark {
    pub at: f64,
    pub until_start: bool,
}

/// `stopMarkOf`: an object with a numeric `at`.
pub fn stop_mark_of(value: &Value) -> Option<StopMark> {
    let mark = record(value)?;
    let at = number(mark.get("at"))?;
    let until_start = matches!(mark.get("untilStart"), Some(Value::Bool(true)));
    Some(StopMark { at, until_start })
}

/// `readStopFile`: the stop mark beside `lock_file`.
pub fn read_stop_file(lock_file: &Path) -> Option<StopMark> {
    stop_mark_of(&read_json(&mark_for(lock_file, ".stopped"))?)
}

/// `writtenAt`: `Math.floor` of the file's mtime in Node's milliseconds; `now` when it cannot be
/// read.
fn written_at(path: &Path, now: f64) -> f64 {
    let Ok(meta) = fs::metadata(path) else {
        return now;
    };
    let Ok(modified) = meta.modified() else {
        return now;
    };
    let (sec, nsec) = match modified.duration_since(std::time::UNIX_EPOCH) {
        Ok(after) => (after.as_secs() as i64, i64::from(after.subsec_nanos())),
        Err(before) => {
            let d = before.duration();
            let (s, n) = (d.as_secs() as i64, i64::from(d.subsec_nanos()));
            if n == 0 {
                (-s, 0)
            } else {
                (-s - 1, 1_000_000_000 - n)
            }
        }
    };
    squeal_keys::js::stat_ms(sec, nsec).floor()
}
