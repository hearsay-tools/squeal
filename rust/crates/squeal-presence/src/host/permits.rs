//! `heldPermits` (`src/core/slow/slot.ts`): which of a slot's permits are held now, and the
//! holder each held permit's lock file records (`readRecord`, `src/core/slow/slot-holding.ts`).
//!
//! What this does to a permit file is what TypeScript's probe does, no more: `permitFree` opens
//! it read-write (created if it vanished since `existsSync`), sets no busy timeout, runs `BEGIN
//! EXCLUSIVE` and at once `ROLLBACK`, and closes. Between the two statements the permit's lock is
//! held, so a daemon taking that permit in the same instant finds it busy and retries on its next
//! pass, as it does beside TypeScript's probe. Nothing is written: no page changes, so no journal
//! is made; a hot journal a dead holder left is rolled back, as any SQLite opener does. A held
//! permit's record is then read through SQLite's `immutable` URI, read-only, which takes no lock.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, ErrorCode, OpenFlags};
use squeal_json::{JsString, MAX_SAFE_INTEGER, Object, Value};
use squeal_states::HeldPermit;

use crate::paths::node_join;

/// The default `slow` group, whose files keep their names from before groups.
pub const SLOW_GROUP: &str = "slow";

/// `heldPermits({ dir, permits, group })` with `uid` the directory's required owner; `None` where
/// it throws: `group` is not a group's name, or `dir` exists and is not `uid`'s private
/// directory. A missing directory or permit file holds none, and none is created.
pub fn held_permits(dir: &str, permits: f64, group: &str, uid: u32) -> Option<Vec<HeldPermit>> {
    let permit = permit_names(group)?;
    let dir_path = Path::new(dir);
    if !dir_path.exists() {
        return Some(Vec::new());
    }
    check_private_dir(dir_path, uid)?;
    let mut held = Vec::new();
    // `for (let i = 0; i < Math.max(1, permits); i++)`: `NaN` runs none.
    let bound = if permits.is_nan() {
        f64::NAN
    } else {
        permits.max(1.0)
    };
    let mut i = 0.0;
    while i < bound {
        let path = node_join(dir_path, &[&permit(i)]);
        i += 1.0;
        if !path.exists() {
            continue;
        }
        match permit_free(&path) {
            Err(_) => held.push(HeldPermit {
                record: kind("unreadable"),
                unknown: true,
            }),
            Ok(true) => {}
            Ok(false) => held.push(HeldPermit {
                record: read_record(&path),
                unknown: false,
            }),
        }
    }
    Some(held)
}

/// `slotFiles(group).permit`: `slow.lock` then `slow.<i>.lock` for the `slow` group,
/// `group.<name>.<i>.lock` for another; `None` for a name that is not a group's word
/// (`/^[A-Za-z0-9][A-Za-z0-9_-]*$/`).
fn permit_names(group: &str) -> Option<Box<dyn Fn(f64) -> String + '_>> {
    if group == SLOW_GROUP {
        return Some(Box::new(|i| {
            if i == 0.0 {
                "slow.lock".to_owned()
            } else {
                format!("slow.{}.lock", squeal_json::number(i))
            }
        }));
    }
    let mut chars = group.chars();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let first = chars.next().is_some_and(|c| c.is_ascii_alphanumeric());
    (first && chars.all(word)).then(|| -> Box<dyn Fn(f64) -> String + '_> {
        Box::new(move |i| format!("group.{group}.{}.lock", squeal_json::number(i)))
    })
}

/// `checkPrivateDir(dir, uid)`: `dir` itself (not a link's target) is a directory owned by `uid`
/// with no group or other bits; `None` where it throws.
#[cfg(unix)]
fn check_private_dir(dir: &Path, uid: u32) -> Option<()> {
    use std::os::unix::fs::MetadataExt;
    let stat = std::fs::symlink_metadata(dir).ok()?;
    (stat.is_dir() && stat.uid() == uid && stat.mode() & 0o077 == 0).then_some(())
}

/// Off Unix Node's `lstat` gives a directory group and other bits, so the check always throws.
#[cfg(not(unix))]
fn check_private_dir(_dir: &Path, _uid: u32) -> Option<()> {
    None
}

/// `permitFree(path)`: `Ok(true)` when its exclusive lock was taken and released, `Ok(false)`
/// when it is held (`SQLITE_BUSY` or `SQLITE_LOCKED`), `Err` on any other failure, the file
/// being no database among them.
fn permit_free(path: &Path) -> rusqlite::Result<bool> {
    // `new DatabaseSync(path)`: read-write, created when missing, no URI.
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags)?;
    let tried = (|| {
        conn.busy_timeout(Duration::ZERO)?;
        conn.execute_batch("BEGIN EXCLUSIVE")?;
        conn.execute_batch("ROLLBACK")
    })();
    let closed = conn.close().map_err(|(_, e)| e);
    match tried {
        Ok(()) => closed.map(|()| true),
        Err(error) if is_busy(&error) => closed.map(|()| false),
        Err(error) => Err(error),
    }
}

/// `isBusy`: the primary result code is `SQLITE_BUSY` (5) or `SQLITE_LOCKED` (6).
fn is_busy(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    )
}

fn kind(kind: &str) -> Value {
    squeal_json::object! { "kind" => kind }
}

/// `permitRecord(path)`: the `holder` row with the files it runs (`readRecord`), read without a
/// lock: `{ kind: "holder", pid, worktreeId, since, files? }`, `{ kind: "missing" }` when it
/// records no holder, `{ kind: "unreadable" }` when the file or its row does not read as one.
pub fn read_record(path: &Path) -> Value {
    let Ok(conn) = Connection::open_with_flags(
        immutable_uri(path),
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return kind("unreadable");
    };
    match holder(&conn) {
        Ok(Some(record)) => record,
        Ok(None) => kind("missing"),
        // `String(error).includes("no such table")`.
        Err(Failure::Sqlite(error)) if error.to_string().contains("no such table") => {
            kind("missing")
        }
        Err(_) => kind("unreadable"),
    }
}

/// Why `readRecord`'s `try` block threw, or its row was refused.
enum Failure {
    Sqlite(rusqlite::Error),
    /// A column Node's `sqlite` cannot give as a JavaScript value, or a field of the wrong type.
    Unreadable,
}

impl From<rusqlite::Error> for Failure {
    fn from(error: rusqlite::Error) -> Self {
        Failure::Sqlite(error)
    }
}

fn holder(conn: &Connection) -> Result<Option<Value>, Failure> {
    let mut statement = conn.prepare("SELECT pid, worktree_id, since FROM holder LIMIT 1")?;
    let mut rows = statement.query([])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let pid = js_value(row.get_ref(0)?)?;
    let worktree_id = js_value(row.get_ref(1)?)?;
    let since = js_value(row.get_ref(2)?)?;
    let (Some(pid), Some(since)) = (safe_integer(&pid), safe_integer(&since)) else {
        return Err(Failure::Unreadable);
    };
    let Value::String(worktree_id) = worktree_id else {
        return Err(Failure::Unreadable);
    };
    let mut record = Object::new();
    record.insert("kind", "holder");
    record.insert("pid", pid);
    record.insert("worktreeId", worktree_id);
    record.insert("since", since);
    if let Some(files) = holding_of(conn, pid as f64, since as f64) {
        record.insert("files", files);
    }
    Ok(Some(Value::Object(record)))
}

/// A column as Node's `sqlite` gives it with `readBigInts` off: an integer outside the safe range
/// throws (`ERR_OUT_OF_RANGE`); text is decoded as UTF-8; a blob is a `Uint8Array`, kept here as
/// an empty array, which no reader takes for a number or a string.
fn js_value(value: ValueRef<'_>) -> Result<Value, Failure> {
    Ok(match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(n) if (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&n) => {
            Value::Int(n)
        }
        ValueRef::Integer(_) => return Err(Failure::Unreadable),
        ValueRef::Real(x) => Value::Real(x),
        ValueRef::Text(bytes) => {
            Value::String(JsString::from(String::from_utf8_lossy(bytes).into_owned()))
        }
        ValueRef::Blob(_) => Value::Array(Vec::new()),
    })
}

/// `Number.isSafeInteger(value)`, as the integer.
fn safe_integer(value: &Value) -> Option<i64> {
    match *value {
        Value::Int(n) => Some(n),
        Value::Real(x) if x.trunc() == x && x.abs() <= MAX_SAFE_INTEGER as f64 => Some(x as i64),
        _ => None,
    }
}

/// `holdingOf(db, pid, since)`: the `holding` row's files when its stamp is the holder's and they
/// parse as `SlotFile`s, kept as written; `None` otherwise, every failure included.
fn holding_of(conn: &Connection, pid: f64, since: f64) -> Option<Value> {
    let mut statement = conn
        .prepare("SELECT pid, since, files FROM holding LIMIT 1")
        .ok()?;
    let mut rows = statement.query([]).ok()?;
    let row = rows.next().ok()??;
    let column = |i| row.get_ref(i).ok().and_then(|v| js_value(v).ok());
    let (stamp_pid, stamp_since, files) = (column(0)?, column(1)?, column(2)?);
    if js_number(&stamp_pid) != Some(pid) || js_number(&stamp_since) != Some(since) {
        return None;
    }
    let files = squeal_json::parse(&files.as_js_str()?.to_string_lossy()).ok()?;
    let list = files.as_array()?;
    list.iter().all(is_slot_file).then_some(files)
}

/// `typeof x === "number"`.
fn js_number(value: &Value) -> Option<f64> {
    match *value {
        Value::Int(n) => Some(n as f64),
        Value::Real(x) => Some(x),
        _ => None,
    }
}

/// `isSlotFile`: an object (an array passes `typeof`, then fails the fields) with a string
/// `project` and `path`, and a `durationMs` that is `null` or a number.
fn is_slot_file(value: &Value) -> bool {
    let duration = matches!(
        value.get("durationMs"),
        Some(Value::Null | Value::Int(_) | Value::Real(_))
    );
    matches!(value, Value::Object(_))
        && value["project"].as_js_str().is_some()
        && value["path"].as_js_str().is_some()
        && duration
}

/// `immutableUrl(path)`: `file://` and the absolute path, every byte but the unreserved ones and
/// `/` percent-encoded, then `?immutable=1`. SQLite decodes the escapes back to the same path.
fn immutable_uri(path: &Path) -> String {
    let absolute: PathBuf = if path.is_absolute() {
        path.to_path_buf()
    } else {
        let cwd = std::env::current_dir().unwrap_or_default();
        squeal_store::layout::normalize(&cwd.join(path))
    };
    let mut uri = String::from("file://");
    for &byte in absolute.to_string_lossy().as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(char::from(byte));
            }
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    uri.push_str("?immutable=1");
    uri
}
