//! `daemonNotes` and `listingFailed` (`readStatusDaemonNotes`, `listingFailedOf` in
//! `src/core/status/remote-status.ts`, `readDaemonNotes` in `src/core/notes.ts`).

use std::collections::HashMap;

use squeal_json::{JsString, Object, Value};
use squeal_store::{Snapshot, StoreError};

use crate::inputs::{DaemonState, HeaderFacts};
use crate::not_run::stored_not_run;

/// Notes kept per worktree (`MAX_PERSISTED_NOTES`).
const MAX_PERSISTED_NOTES: usize = 20;

/// The text of the scheduler's note when a runner's `testFiles` threw (`LISTING_FAILED`).
const LISTING_FAILED: &str = "runner testFiles failed: ";

/// The `meta` key of a worktree's notes (`worktreeMetaKey("notes", id)`).
pub fn notes_meta_key(worktree_id: &str) -> String {
    format!("notes.{worktree_id}")
}

/// `readStatusDaemonNotes`: each note as `DaemonNote` JSON, oldest first, the latest of each
/// topic, with the not-run reason stored on it.
pub fn daemon_notes(s: &Snapshot<'_>, worktree_id: &str) -> Result<Vec<Value>, StoreError> {
    Ok(daemon_notes_of(
        s.meta(&notes_meta_key(worktree_id))?.as_deref(),
    ))
}

/// [`daemon_notes`] from the stored value.
pub fn daemon_notes_of(raw: Option<&str>) -> Vec<Value> {
    let list = parse_list(raw);
    let notes: Vec<Object> = list.iter().filter_map(to_note).collect();
    let notes = &notes[notes.len().saturating_sub(MAX_PERSISTED_NOTES)..];
    let mut latest: HashMap<&JsString, usize> = HashMap::new();
    for (i, note) in notes.iter().enumerate() {
        if let Some(topic) = note.get("topic").and_then(Value::as_js_str) {
            latest.insert(topic, i);
        }
    }
    let reasons = stored_reasons(&list);
    notes
        .iter()
        .enumerate()
        .filter(
            |(i, note)| match note.get("topic").and_then(Value::as_js_str) {
                Some(topic) => latest.get(topic) == Some(i),
                None => true,
            },
        )
        .map(|(_, note)| {
            let id = note_id(note.get("at"), note.get("topic"), note.get("text"));
            let mut note = note.clone();
            if let Some(reason) = reasons.get(&id) {
                note.insert("notRun", reason.clone());
            }
            Value::Object(note)
        })
        .collect()
}

fn parse_list(raw: Option<&str>) -> Vec<Value> {
    match raw.map(squeal_json::parse) {
        Some(Ok(Value::Array(items))) => items,
        _ => Vec::new(),
    }
}

/// `toNote`: a stored item as a note, its members in `DaemonNote` order; `None` when malformed.
fn to_note(item: &Value) -> Option<Object> {
    // `typeof item === "object"`: an array reads no `at`, so it is dropped below too.
    let v = item.as_object()?;
    let at = v
        .get("at")
        .filter(|a| matches!(a, Value::Int(_) | Value::Real(_)))?;
    let text = v.get("text").and_then(Value::as_js_str)?;
    let revision = v
        .get("revision")
        .filter(|r| matches!(r, Value::Null | Value::Int(_) | Value::Real(_)))?;
    let mut note = Object::new();
    note.insert("at", at.clone());
    note.insert("revision", revision.clone());
    note.insert("text", text);
    if let Some(stopped) = v.get("stopped").and_then(stopped_of) {
        note.insert("stopped", stopped);
    }
    if let Some(exit_of) = v.get("exitOf").and_then(Value::as_js_str) {
        note.insert("exitOf", exit_of);
    }
    if let Some(topic) = v.get("topic").and_then(Value::as_js_str) {
        note.insert("topic", topic);
    }
    Some(note)
}

/// `stoppedOf`: `{ what, commands }` when `what` is a string and `commands` strings only.
fn stopped_of(value: &Value) -> Option<Value> {
    let v = value.as_object()?;
    let what = v.get("what")?.as_js_str()?;
    let commands = v.get("commands")?.as_array()?;
    if !commands.iter().all(|c| c.as_js_str().is_some()) {
        return None;
    }
    let mut out = Object::new();
    out.insert("what", what);
    out.insert("commands", Value::Array(commands.clone()));
    Some(Value::Object(out))
}

/// `storedNoteReasons`: the not-run reason of each stored note that has one, by `noteId`.
fn stored_reasons(list: &[Value]) -> HashMap<String, Value> {
    let mut reasons = HashMap::new();
    for item in list {
        // `typeof item === "object"`: an array reads every member as `undefined`.
        let member = |key: &str| item.as_object().and_then(|o| o.get(key));
        let text = member("text");
        // The prefix is ASCII: its bytes are its code units, and the rest keeps lone surrogates.
        let sentence = text
            .and_then(Value::as_js_str)
            .filter(|t| starts_with(t, LISTING_FAILED))
            .map_or_else(JsString::new, |t| {
                t.slice(LISTING_FAILED.len(), t.len_utf16())
            });
        if let Some(reason) = stored_not_run(member("notRun"), &sentence) {
            reasons.insert(note_id(member("at"), member("topic"), text), reason);
        }
    }
    reasons
}

/// `noteId`: `JSON.stringify([at, topic if a string else null, text])`, `undefined` as `null`.
fn note_id(at: Option<&Value>, topic: Option<&Value>, text: Option<&Value>) -> String {
    let topic = topic.filter(|t| t.as_js_str().is_some());
    let item = |v: Option<&Value>| v.cloned().unwrap_or(Value::Null);
    squeal_json::to_string(&Value::Array(vec![item(at), item(topic), item(text)]))
}

/// `listingFailedOf`: the latest listing failure's reason at the current revision, while the
/// live daemon has listed no test file.
pub fn listing_failed(notes: &[Value], header: &HeaderFacts, daemon: DaemonState) -> Object {
    let mut out = Object::new();
    if header.test_files_listed != Some(false) || !daemon.is_alive() {
        return out;
    }
    let failed = notes.iter().rev().find(|n| {
        n.get("text")
            .and_then(Value::as_js_str)
            .is_some_and(|t| starts_with(t, LISTING_FAILED))
    });
    let Some(note) = failed else {
        return out;
    };
    if !same_revision(note.get("revision"), header.revision) {
        return out;
    }
    let text = note
        .get("text")
        .and_then(Value::as_js_str)
        .expect("a note's text");
    out.insert(
        "listingFailed",
        text.slice(LISTING_FAILED.len(), text.len_utf16()),
    );
    if let Some(reason) = note.get("notRun").filter(|r| !r.is_null()) {
        out.insert("listingFailedNotRun", reason.clone());
    }
    out
}

fn starts_with(text: &JsString, prefix: &str) -> bool {
    let mut units = text.units();
    prefix.encode_utf16().all(|u| units.next() == Some(u))
}

/// `note.revision !== header.revision` negated: `null` equals `null`, numbers by value.
fn same_revision(note: Option<&Value>, header: Option<f64>) -> bool {
    match (note.and_then(crate::notes::number), header) {
        (Some(a), Some(b)) => a == b,
        (None, None) => note.is_some_and(Value::is_null),
        _ => false,
    }
}
