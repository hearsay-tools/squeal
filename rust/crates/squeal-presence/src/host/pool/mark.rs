//! The pool's demand marks (`src/core/capacity/marks.ts`): `pool.mark.<sha256(id)[:16]>`, one
//! JSON line each, written beside and renamed over, read while younger than 30 s.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use squeal_json::{JsString, Object, Value};

/// Every mark's file name starts so (`MARK_PREFIX`); an exec command's continues `exec.`.
pub const MARK_PREFIX: &str = "pool.mark.";
/// A mark older than this, by its file's mtime on the wall clock, is stale
/// (`SLOT_WAITER_FRESH_MS`).
pub const MARK_FRESH_MS: f64 = 30_000.0;

/// A project's cap (`capacity.projects[<root>]`): the permits its daemons hold at most together.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectCap {
    pub id: JsString,
    pub slots: u64,
}

/// The fields an external command's mark adds (`ExecMarkInfo`, spec 030 D6), `kind: "exec"`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExecMark {
    pub pid: u64,
    /// The `pool.<i>.lock` it holds; `None` (`null`) while it waits.
    pub permit_index: Option<u64>,
    pub worktree_id: JsString,
    pub command: JsString,
}

/// A mark (`PoolMark`): one holder's demand and what it holds. Counts are JavaScript's
/// non-negative integers (`isCount`); one above `u64::MAX` saturates. Absent optional fields
/// stay absent: a reader counts a mark's grant for missing `cores` or `background`.
#[derive(Debug, Clone, PartialEq)]
pub struct PoolMark {
    /// A worktree id, an `exec.<hash>` id or `runner-host:<root>`.
    pub id: JsString,
    /// Workers its waiting and running tiers want; 0 states CPU only (an edit's mark).
    pub want: u64,
    /// Permits it holds.
    pub grant: u64,
    /// Since when its oldest tier waits, wall-clock epoch milliseconds; `None` (`null`) when
    /// none waits.
    pub since: Option<f64>,
    pub project: Option<ProjectCap>,
    /// Its waiter is in the slow lane (`slow: true`).
    pub slow: bool,
    /// Its waiter's fewest workers, kept only above 1.
    pub least: Option<u64>,
    /// Cores its process tree used; written rounded to two decimals.
    pub cores: Option<f64>,
    /// Permits its background tiers hold, of `grant`.
    pub background: Option<u64>,
    pub exec: Option<ExecMark>,
}

/// `sha256(id)[:16]`, the id as Node hashes a string: UTF-8, a lone surrogate as U+FFFD.
fn hash16(id: &JsString) -> String {
    squeal_keys::digest::sha256_hex(&[id.to_string_lossy().as_bytes()])[..16].to_owned()
}

/// `markPath(dir, id)`'s name: `pool.mark.<sha256(id)[:16]>`.
pub fn mark_file(id: &JsString) -> String {
    format!("{MARK_PREFIX}{}", hash16(id))
}

/// `isCount`: a number that is a non-negative integer.
fn count(value: Option<&Value>) -> Option<u64> {
    match value? {
        Value::Int(n) => u64::try_from(*n).ok(),
        Value::Real(x) if x.is_finite() && x.trunc() == *x && *x >= 0.0 => Some(*x as u64),
        _ => None,
    }
}

fn number(value: Option<&Value>) -> Option<f64> {
    match value? {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// `Math.round`: halves toward `+Infinity`.
fn math_round(x: f64) -> f64 {
    if !x.is_finite() || x.trunc() == x {
        return x;
    }
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

impl PoolMark {
    /// `parseMark(text)`: `None` where TypeScript returns `null` or `JSON.parse` throws.
    pub fn parse(text: &str) -> Option<PoolMark> {
        let raw = squeal_json::parse(text).ok()?;
        let record = raw.as_object()?;
        let id = record.get("id")?.as_js_str()?.clone();
        let want = count(record.get("want"))?;
        let grant = count(record.get("grant"))?;
        let since = match record.get("since")? {
            Value::Null => None,
            other => Some(number(Some(other))?),
        };
        let project = match record.get("project") {
            None | Some(Value::Null) => None,
            Some(p) => match (
                p.get("id").and_then(Value::as_js_str),
                count(p.get("slots")),
            ) {
                (Some(id), Some(slots)) => Some(ProjectCap {
                    id: id.clone(),
                    slots,
                }),
                _ => None,
            },
        };
        Some(PoolMark {
            id,
            want,
            grant,
            since,
            project,
            slow: matches!(record.get("slow"), Some(Value::Bool(true))),
            least: count(record.get("least")).filter(|&n| n > 1),
            cores: number(record.get("cores")).filter(|c| c.is_finite() && *c >= 0.0),
            background: count(record.get("background")),
            exec: exec_of(record),
        })
    }

    /// `JSON.stringify(body)` and a newline, as `writeMarkAt` writes it.
    pub fn body(&self) -> String {
        let mut body = Object::new();
        body.insert("v", 1_i64);
        body.insert("id", &self.id);
        body.insert("want", self.want as f64);
        body.insert("grant", self.grant as f64);
        body.insert("since", self.since.map_or(Value::Null, Value::from));
        body.insert(
            "project",
            self.project.as_ref().map_or(Value::Null, |p| {
                squeal_json::object! { "id" => &p.id, "slots" => p.slots as f64 }
            }),
        );
        if self.slow {
            body.insert("slow", true);
        }
        if let Some(least) = self.least.filter(|&n| n > 1) {
            body.insert("least", least as f64);
        }
        if let Some(cores) = self.cores {
            body.insert("cores", math_round(cores * 100.0) / 100.0);
        }
        if let Some(background) = self.background {
            body.insert("background", background as f64);
        }
        if let Some(exec) = &self.exec {
            body.insert("kind", "exec");
            body.insert("pid", exec.pid as f64);
            body.insert(
                "permitIndex",
                exec.permit_index
                    .map_or(Value::Null, |i| Value::from(i as f64)),
            );
            body.insert("worktreeId", &exec.worktree_id);
            body.insert("command", &exec.command);
        }
        format!("{}\n", squeal_json::to_string(&Value::Object(body)))
    }
}

/// `execInfoOf`: the exec fields, none when any is missing or malformed.
fn exec_of(record: &Object) -> Option<ExecMark> {
    if !matches!(record.get("kind"), Some(v) if *v == "exec") {
        return None;
    }
    let pid = count(record.get("pid"))?;
    let worktree_id = record.get("worktreeId")?.as_js_str()?.clone();
    let command = record.get("command")?.as_js_str()?.clone();
    let permit_index = match record.get("permitIndex")? {
        Value::Null => None,
        other => Some(count(Some(other))?),
    };
    Some(ExecMark {
        pid,
        permit_index,
        worktree_id,
        command,
    })
}

/// `writeMark(dir, mark)`: the body to `<mark>.tmp`, mode 0600, then renamed over `<mark>`, so a
/// reader never sees half of it. The fixed `.tmp` name is TypeScript's. Unlike `writeFileSync`,
/// an existing `.tmp` (a crashed writer's, or a planted link) is unlinked and the file created
/// anew with `O_EXCL | O_NOFOLLOW`, so the write can never open, truncate or close another file,
/// a live permit included. A writer racing on the same `.tmp` makes this call fail.
pub fn write_mark(dir: &Path, mark: &PoolMark) -> io::Result<()> {
    let path = dir.join(mark_file(&mark.id));
    let mut tmp = path.clone().into_os_string();
    tmp.push(".tmp");
    match fs::remove_file(&tmp) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&tmp)?;
    file.write_all(mark.body().as_bytes())?;
    drop(file);
    fs::rename(&tmp, &path)
}

/// `clearMark(dir, id)`: removes the mark; a missing one is no error.
pub fn clear_mark(dir: &Path, id: &JsString) -> io::Result<()> {
    match fs::remove_file(dir.join(mark_file(id))) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// `readMarks(dir, ownId, now)` for a reader with several own ids (one per worktree it serves):
/// every other fresh mark, read now from disk. Skips names that are not marks, `.tmp` files, the
/// own ids' files and marks stating an own id, marks whose mtime is `MARK_FRESH_MS` or more
/// before `now_ms` (wall-clock epoch milliseconds, `mtimeMs` as Node computes it), and marks that
/// cannot be read or parsed. Exec and runner-host marks are kept.
///
/// Stricter than TypeScript, which follows links and would block on a FIFO: only a regular file
/// with one link is opened (`lstat`), with `O_NOFOLLOW | O_NONBLOCK`, and dropped unread unless
/// the opened file is the same one. An unreadable directory is an error; TypeScript reads it as
/// no marks.
pub fn read_marks(dir: &Path, own: &[&JsString], now_ms: f64) -> io::Result<Vec<PoolMark>> {
    let own_files: HashSet<String> = own.iter().map(|id| mark_file(id)).collect();
    let mut marks = Vec::new();
    for entry in fs::read_dir(dir)? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !name.starts_with(MARK_PREFIX) || name.ends_with(".tmp") || own_files.contains(name) {
            continue;
        }
        let Some(text) = read_mark_file(&entry.path(), now_ms) else {
            continue;
        };
        if let Some(mark) = PoolMark::parse(&text)
            && !own.contains(&&mark.id)
        {
            marks.push(mark);
        }
    }
    Ok(marks)
}

/// A fresh mark file's text, or `None`; see [`read_marks`].
fn read_mark_file(path: &Path, now_ms: f64) -> Option<String> {
    let before = fs::symlink_metadata(path).ok()?;
    if !before.file_type().is_file() || before.nlink() != 1 {
        return None;
    }
    let mut file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    let stat = file.metadata().ok()?;
    if (stat.dev(), stat.ino()) != (before.dev(), before.ino()) || stat.nlink() != 1 {
        return None;
    }
    let mtime_ms = stat.mtime() as f64 * 1000.0 + stat.mtime_nsec() as f64 / 1e6;
    if now_ms - mtime_ms >= MARK_FRESH_MS {
        return None;
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}
