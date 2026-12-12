//! What `held-commands.ts` reads besides the store: a worktree's `commandHold` entries
//! (`parseCommandHolds` of `scheduler/hold-rows.ts`) and the external commands' pool marks
//! (`readMarks` of `capacity/marks.ts`, its `kind: "exec"` fields only; spec 030 D5).

use std::fs;
use std::os::unix::ffi::OsStrExt;

use squeal_json::{JsString, Object, Value};

use crate::model::path::join;
use crate::model::sql::number_of;
use crate::model::work::{HarnessProcess, to_harness};

/// `CommandHoldEntry`, as `ps` reads it. Free text keeps its JavaScript units (review wave-3b
/// B2): a lone surrogate in a stored hold's command stays in the model and its output.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandHoldEntry {
    pub token: JsString,
    pub since: f64,
    pub until: f64,
    pub command: JsString,
    pub wrapper: Option<HarnessProcess>,
    pub child: Option<HarnessProcess>,
    /// `"local"` or `"remote"`; `None` when absent or anything else.
    pub placement: Option<String>,
    /// Kept only with `placement: "remote"`.
    pub remote_machine_id: Option<JsString>,
}

/// `isRecord`: an object, not an array.
fn record(value: &Value) -> Option<&Object> {
    value.as_object()
}

/// `typeof o[key] === "string"`: any JavaScript string, lone surrogates included.
fn text(o: &Object, key: &str) -> Option<JsString> {
    o.get(key).and_then(Value::as_js_str).cloned()
}

/// `parseCommandHolds(raw)`: `{v: 1, entries: [...]}`'s valid entries; none for anything else.
pub fn parse_command_holds(raw: Option<&str>) -> Vec<CommandHoldEntry> {
    let Some(row) = raw.and_then(|r| squeal_json::parse(r).ok()) else {
        return Vec::new();
    };
    let Some(row) = record(&row) else {
        return Vec::new();
    };
    if row.get("v").and_then(number_of) != Some(1.0) {
        return Vec::new();
    }
    let Some(Value::Array(entries)) = row.get("entries") else {
        return Vec::new();
    };
    entries.iter().filter_map(command_hold).collect()
}

/// `isCommandHold` then `placedAsRead`.
fn command_hold(entry: &Value) -> Option<CommandHoldEntry> {
    let o = record(entry)?;
    // `null`, or a harness process; a missing one is neither.
    let process = |key: &str| match o.get(key)? {
        Value::Null => Some(None),
        other => to_harness(other).map(Some),
    };
    // An enum: only the two exact values are placements.
    let placement = o
        .get("placement")
        .and_then(Value::as_str)
        .filter(|p| *p == "local" || *p == "remote")
        .map(str::to_owned);
    let remote_machine_id = match placement.as_deref() {
        Some("remote") => text(o, "remoteMachineId"),
        _ => None,
    };
    Some(CommandHoldEntry {
        token: text(o, "token")?,
        since: o.get("since").and_then(number_of)?,
        until: o.get("until").and_then(number_of)?,
        command: text(o, "command")?,
        wrapper: process("wrapper")?,
        child: process("child")?,
        placement,
        remote_machine_id,
    })
}

/// `ExecMarkInfo`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExecMark {
    pub pid: f64,
    pub permit_index: Option<f64>,
    pub worktree_id: JsString,
    pub command: JsString,
}

/// `MARK_PREFIX`.
const MARK_PREFIX: &str = "pool.mark.";
/// `SLOT_WAITER_FRESH_MS`: a mark older than this is a dead holder's.
const FRESH_MS: f64 = 30_000.0;
/// `markPath(dir, "")`'s name: `hash16("")`, the reader's own mark when it has no id.
const OWN_MARK: &str = "pool.mark.e3b0c44298fc1c14";

/// `isCount`: a non-negative integer.
fn count(value: Option<&Value>) -> Option<f64> {
    let n = value.and_then(number_of)?;
    (n.is_finite() && n.fract() == 0.0 && n >= 0.0).then_some(n)
}

/// `readMarks(dir, "", now)`'s exec infos: each fresh mark that parses, in `readdirSync`'s
/// order (libuv sorts names by `strcmp`), with its `kind: "exec"` fields when all are valid.
pub fn exec_marks_in(dir: &str, now: f64) -> Vec<ExecMark> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let Ok(mut names) = entries
        .map(|e| e.map(|e| e.file_name()))
        .collect::<Result<Vec<_>, _>>()
    else {
        return Vec::new();
    };
    names.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    let mut marks = Vec::new();
    for name in names {
        let name = name.to_string_lossy();
        if !name.starts_with(MARK_PREFIX) || name.ends_with(".tmp") || name == OWN_MARK {
            continue;
        }
        let path = join(&[dir, &name]);
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if now - mtime_ms(&meta) >= FRESH_MS {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        if let Some(Some(exec)) = parse_mark(&String::from_utf8_lossy(&bytes)) {
            marks.push(exec);
        }
    }
    marks
}

fn mtime_ms(meta: &fs::Metadata) -> f64 {
    use std::os::unix::fs::MetadataExt;
    squeal_keys::js::stat_ms(meta.mtime(), meta.mtime_nsec())
}

/// `parseMark(text)`: `None` when it is no mark (`JSON.parse` throwing included), else its exec
/// info, `None` inside when it has none.
fn parse_mark(text: &str) -> Option<Option<ExecMark>> {
    let raw = squeal_json::parse(text).ok()?;
    let empty = Object::new();
    // `typeof raw === "object"`: an array is one, with no fields.
    let record = match &raw {
        Value::Object(o) => o,
        Value::Array(_) => &empty,
        _ => return None,
    };
    let id = record.get("id").and_then(Value::as_js_str)?;
    count(record.get("want"))?;
    count(record.get("grant"))?;
    match record.get("since") {
        Some(Value::Null) => {}
        Some(v) if number_of(v).is_some() => {}
        _ => return None,
    }
    // `mark.id !== ownId`: the reader's own id is `""`.
    if id.is_empty() {
        return None;
    }
    Some(exec_info(record))
}

/// `execInfoOf`: none when any field is missing or malformed.
fn exec_info(record: &Object) -> Option<ExecMark> {
    if record.get("kind").and_then(Value::as_str) != Some("exec") {
        return None;
    }
    let pid = count(record.get("pid"))?;
    let worktree_id = text(record, "worktreeId")?;
    let command = text(record, "command")?;
    let permit_index = match record.get("permitIndex") {
        Some(Value::Null) => None,
        other => Some(count(other)?),
    };
    Some(ExecMark {
        pid,
        permit_index,
        worktree_id,
        command,
    })
}
