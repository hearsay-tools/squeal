//! The `meta` rows presence reads (`src/core/presence/stored.ts`, `src/core/notes.ts`), the
//! daemon's start token (`createWorktreeRepo` in `src/core/store/repos/worktrees.ts`) and the
//! runs a daemon left open. Each parser returns `None` where TypeScript's returns `null`.

use squeal_json::{JsString, Value};
use squeal_store::repos::DaemonRecord;
use squeal_store::{Snapshot, StoreError, Stored};

use crate::marks::{StopMark, number, record, stop_mark_of};

/// The `meta` key `<prefix><worktree id>` (`worktreeMetaKey`).
pub fn meta_key(prefix: &str, worktree_id: &str) -> String {
    format!("{prefix}{worktree_id}")
}

fn parsed(text: Option<String>) -> Option<Value> {
    squeal_json::parse(&text?).ok()
}

fn js_string(value: Option<&Value>) -> Option<JsString> {
    value?.as_js_str().cloned()
}

/// The daemon's start token: the `daemon-token:` row's `token` when its `startedAt` and
/// `squealVersion` are the record's (`toDaemonToken`), else none. Not yet in
/// `squeal_store::repos::worktree` (row 032-12 `NOTES.md`).
pub fn daemon_token(
    s: &Snapshot<'_>,
    worktree_id: &str,
    daemon: &DaemonRecord,
) -> Result<Option<JsString>, StoreError> {
    let Some(value) = parsed(s.meta(&meta_key("daemon-token:", worktree_id))?) else {
        return Ok(None);
    };
    let Some(row) = record(&value) else {
        return Ok(None);
    };
    let Some(token) = js_string(row.get("token")) else {
        return Ok(None);
    };
    let started = number(row.get("startedAt")) == Some(daemon.started_at as f64);
    let version = row.get("squealVersion").and_then(Value::as_js_str);
    let same = version.is_some_and(|v| *v == *daemon.squeal_version.as_str());
    Ok((started && same).then_some(token))
}

/// A handoff claim (`HandoffClaim`), its `attempt` unread.
#[derive(Debug, Clone, PartialEq)]
pub struct HandoffClaim {
    pub from: JsString,
    pub to: JsString,
    pub at: f64,
    pub bound_at: f64,
}

/// `readHandoff`.
pub fn read_handoff(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<Option<HandoffClaim>, StoreError> {
    let value = parsed(s.meta(&meta_key("daemon-handoff:", worktree_id))?);
    Ok(value.as_ref().and_then(record).and_then(|claim| {
        Some(HandoffClaim {
            from: js_string(claim.get("from"))?,
            to: js_string(claim.get("to"))?,
            at: number(claim.get("at"))?,
            bound_at: number(claim.get("boundAt"))?,
        })
    }))
}

/// A handoff that ended with a daemon older than its claim (`ShortHandoff`).
#[derive(Debug, Clone, PartialEq)]
pub struct ShortHandoff {
    pub of: JsString,
    pub version: JsString,
    pub claimed: JsString,
    pub at: f64,
}

/// `readShortHandoff`.
pub fn read_short_handoff(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<Option<ShortHandoff>, StoreError> {
    let value = parsed(s.meta(&meta_key("daemon-handoff-short:", worktree_id))?);
    Ok(value.as_ref().and_then(record).and_then(|mark| {
        Some(ShortHandoff {
            of: js_string(mark.get("of"))?,
            version: js_string(mark.get("version"))?,
            claimed: js_string(mark.get("claimed"))?,
            at: number(mark.get("at"))?,
        })
    }))
}

/// `readLegacyStop`: the `daemon-stopped:` row an earlier release wrote.
pub fn read_legacy_stop(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<Option<StopMark>, StoreError> {
    let value = parsed(s.meta(&meta_key("daemon-stopped:", worktree_id))?);
    Ok(value.as_ref().and_then(stop_mark_of))
}

/// `readFeedDelivered`: `Number(raw)` when finite.
pub fn read_feed_delivered(s: &Snapshot<'_>, worktree_id: &str) -> Result<Option<f64>, StoreError> {
    let raw = s.meta(&meta_key("feed-delivered:", worktree_id))?;
    Ok(raw
        .map(|raw| crate::js::string_to_number(&raw))
        .filter(|at| at.is_finite()))
}

/// The notes a daemon keeps (`MAX_PERSISTED_NOTES`).
pub const MAX_PERSISTED_NOTES: usize = 20;

/// One kept note, as far as presence reads it.
struct Note {
    at: f64,
    exit_of: Option<JsString>,
    topic: Option<JsString>,
}

/// The time of the first note `readDaemonNotes` keeps whose `exitOf` is `incarnation`.
pub fn exit_note_at(
    s: &Snapshot<'_>,
    worktree_id: &str,
    incarnation: &JsString,
) -> Result<Option<f64>, StoreError> {
    let list = match parsed(s.meta(&meta_key("notes.", worktree_id))?) {
        Some(Value::Array(items)) => items,
        _ => return Ok(None),
    };
    let notes: Vec<Note> = list.iter().filter_map(note_of).collect();
    let notes = &notes[notes.len().saturating_sub(MAX_PERSISTED_NOTES)..];
    let latest = |topic: &JsString, i: usize| {
        notes.iter().rposition(|n| n.topic.as_ref() == Some(topic)) == Some(i)
    };
    Ok(notes
        .iter()
        .enumerate()
        .filter(|(i, n)| n.topic.as_ref().is_none_or(|t| latest(t, *i)))
        .find(|(_, n)| n.exit_of.as_ref() == Some(incarnation))
        .map(|(_, n)| n.at))
}

/// `toNote`: an object with a numeric `at`, a string `text` and a `revision` null or numeric.
fn note_of(item: &Value) -> Option<Note> {
    // `typeof item === "object"` admits an array, whose fields then read as missing.
    let fields = match item {
        Value::Object(fields) => Some(fields),
        Value::Array(_) => None,
        _ => return None,
    };
    let get = |key: &str| fields.and_then(|f| f.get(key));
    let at = number(get("at"))?;
    get("text")?.as_js_str()?;
    match get("revision") {
        Some(Value::Null | Value::Int(_) | Value::Real(_)) => {}
        _ => return None,
    }
    Some(Note {
        at,
        exit_of: js_string(get("exitOf")),
        topic: js_string(get("topic")),
    })
}

/// A run a dead daemon left open (`InFlightRun`).
#[derive(Debug, Clone, PartialEq)]
pub struct InFlightRun {
    pub id: String,
    pub revision: i64,
    /// Its test files, as stored.
    pub test_files: Value,
}

/// `RunRepo.inFlight`: the runs of `worktree_id` with no end started at or after
/// `started_since`, oldest first.
pub fn in_flight(
    s: &Snapshot<'_>,
    worktree_id: &str,
    started_since: i64,
) -> Result<Vec<InFlightRun>, StoreError> {
    let tail = "WHERE worktree_id = ?1 AND end_state IS NULL AND started_at >= ?2 \
                ORDER BY started_at, rowid";
    let rows = s.select(
        "runs",
        &["id", "revision", "test_files"],
        tail,
        (worktree_id, started_since),
    )?;
    let decode = |column: &str, reason: &str| StoreError::Decode {
        store: s.store().to_owned(),
        column: column.to_owned(),
        reason: reason.to_owned(),
    };
    rows.iter()
        .map(|row| {
            let (Some(Stored::Text(id)), Some(Stored::Integer(revision))) =
                (row.get("id"), row.get("revision"))
            else {
                return Err(decode("id", "is not text, or revision not an integer"));
            };
            let Some(Stored::Text(files)) = row.get("test_files") else {
                return Err(decode("test_files", "is not text"));
            };
            let test_files =
                squeal_json::parse(files).map_err(|_| decode("test_files", "is not JSON"))?;
            Ok(InFlightRun {
                id: id.clone(),
                revision: *revision,
                test_files,
            })
        })
        .collect()
}
