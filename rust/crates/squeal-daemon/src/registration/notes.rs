//! The worktree's stored notes (`notes.<id>`, TS `src/core/notes.ts`), which
//! status shows: 20 in all, three of one topic, only its latest shown. All
//! jobs return owned data and touch the one `meta` row.
use super::epoch;
use crate::{
    host_pool::settings::HostSettings,
    journal::queue::Request,
    scratch::Scratch,
    writer::{self, Job, Priority, Writer},
};
use rusqlite::{OptionalExtension, Transaction};
use squeal_json::{JsString, Object, Value, parse, to_string};
use squeal_store::StoreKind;
use std::io;

pub(super) fn key(id: &str) -> String {
    format!("notes.{id}")
}

pub(super) fn read(tx: &Transaction<'_>, key: &str) -> rusqlite::Result<Option<String>> {
    tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
        .optional()
}

/// An empty value drops the row.
pub(super) fn set(tx: &Transaction<'_>, key: &str, value: &str) -> rusqlite::Result<()> {
    if value.is_empty() {
        tx.execute("DELETE FROM meta WHERE key=?", [key])?;
    } else {
        tx.execute(
            "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
            [key, value],
        )?;
    }
    Ok(())
}

/// Stored separately from the result ledger. Read afresh for a hook or status.
pub(crate) fn commit_report(id: &str, value: String) -> Job<()> {
    let key = format!("commit-reports:{id}");
    Job::new(id.to_owned(), Priority::Ledger, move |tx| {
        set(tx, &key, &value)
    })
    .declared(writer::Effect::no_result)
}

/// The remote lane and the status line for a refused import.
/// Its callback supplies a key, so do not assume future uses are as narrow.
pub(crate) fn remote(id: &str, key: String, value: String) -> Job<()> {
    let known = key.starts_with("remote-machine:")
        || key.starts_with("remote-git:")
        || key.starts_with("remote-pool:")
        || key.starts_with("remote-summary:")
        || key.starts_with("shared-refused:");
    let write = Job::new(id.to_owned(), Priority::Ledger, move |tx| {
        set(tx, &key, &value)
    });
    if known {
        // These meta families never change a result, key, witness or inventory.
        write.declared(writer::Effect::no_result)
    } else {
        write
    }
}

/// Only `notes.<id>`: status text, never an input to a key, observation,
/// journal decision or cached test result. Not a general rule for `meta`.
pub(crate) fn note_only() -> writer::Effect {
    writer::Effect::no_result()
}

pub(super) fn list(raw: Option<String>) -> Vec<Value> {
    match raw.and_then(|s| parse(&s).ok()) {
        Some(Value::Array(rows)) => rows,
        _ => vec![],
    }
}

/// Adds a note of `topic`. Without a `revision`, the latest committed one.
pub(crate) fn add(
    id: &str,
    text: &str,
    topic: Option<&str>,
    revision: Option<i64>,
    reason: Option<Value>,
) -> io::Result<Job<()>> {
    let mut note = plain(epoch()?, text.into(), topic.map(Into::into));
    if let Some(reason) = reason {
        note.insert("notRun", reason);
    }
    let id = id.to_owned();
    Ok(Job::new(id.clone(), Priority::Ledger, move |tx| {
        insert(tx, &id, note.clone(), revision)
    })
    .declared(note_only))
}

pub(crate) fn plain(at: i64, text: JsString, topic: Option<JsString>) -> Object {
    let mut note = Object::new();
    note.insert("at", at);
    if let Some(topic) = topic {
        note.insert("topic", topic);
    }
    note.insert(
        "text",
        squeal_keys::volatile::strip_vt_control(&text, squeal_keys::volatile::VtPattern::Node24_21),
    );
    note
}

/// `note` has its time and text, and may have a topic.
pub(crate) fn insert(
    tx: &Transaction<'_>,
    id: &str,
    mut note: Object,
    revision: Option<i64>,
) -> rusqlite::Result<()> {
    let key = key(id);
    let mut rows = list(read(tx, &key)?);
    // Asynchronous lane callbacks have no owner borrow. Snapshot the latest
    // committed revision in the same writer turn as the note.
    let revision = match revision {
        Some(n) => n,
        None => tx.query_row(
            "SELECT coalesce(max(number),0) FROM revisions WHERE worktree_id=?",
            [&id],
            |r| r.get(0),
        )?,
    };
    note.insert("revision", revision);
    append(&mut rows, Value::Object(note));
    set(tx, &key, &to_string(&Value::Array(rows)))
}

pub(super) fn append(rows: &mut Vec<Value>, note: Value) {
    let named = note.get("topic").is_some();
    let same = |v: &Value| named && v["topic"] == note["topic"];
    let mut drop = (rows.iter().filter(|v| same(v)).count()).saturating_sub(2);
    rows.retain(|v| {
        let old = drop > 0 && same(v);
        drop -= usize::from(old);
        !old
    });
    rows.push(note);
    rows.drain(..rows.len().saturating_sub(20));
}

/// The text of the last note of `topic`.
pub(crate) fn latest(
    tx: &Transaction<'_>,
    id: &str,
    topic: &str,
) -> rusqlite::Result<Option<String>> {
    let rows = list(read(tx, &key(id))?);
    let last = rows.iter().rfind(|v| v["topic"].as_str() == Some(topic));
    Ok(last.and_then(|v| v["text"].as_str()).map(str::to_owned))
}

/// Drops every note of `topic`: what it said is over.
pub(crate) fn clear(tx: &Transaction<'_>, id: &str, topic: &str) -> rusqlite::Result<()> {
    let key = key(id);
    let mut rows = list(read(tx, &key)?);
    let before = rows.len();
    rows.retain(|v| v["topic"].as_str() != Some(topic));
    if rows.len() == before {
        return Ok(());
    }
    let text = to_string(&Value::Array(rows));
    set(tx, &key, if text == "[]" { "" } else { &text })
}

/// The user config's problems, unless the newest note about that file says
/// the same (`capacityReader`). Before the engine starts, so it may wait.
pub(crate) fn note_settings(scratch: &Scratch, writer: &Writer, found: &HostSettings) {
    let id = &found.config.id;
    let said = writer::snapshot(scratch, StoreKind::Main, |tx| read(tx, &key(id)));
    let path = found.path.to_string_lossy();
    let last = |rows: Vec<Value>| {
        let texts = rows.iter().rev().filter_map(|v| v["text"].as_str());
        let mut about = texts.filter(|t| t.starts_with(&*path));
        about.next().map(str::to_owned)
    };
    let told = said.and_then(|raw| {
        let Some(text) = found.note_after(last(list(raw)).as_deref()) else {
            return Ok(());
        };
        Request::new(add(id, text, None, None, None)?).wait(writer)
    });
    if let Err(e) = told {
        eprintln!("cannot store a note about {path}: {e}");
    }
}
