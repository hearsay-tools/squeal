//! Read the same internal evidence when there is no status snapshot (retry,
//! proof). No store transaction escapes these reads. Explicit null notRun
//! must not be reinterpreted from prose written by a legacy daemon.
use super::{FileOutage, RemoteOutage, file_outage, snapshot_outage};
use squeal_json::{Value, object};
use squeal_states::reads::meta_json;
use squeal_store::{
    Snapshot, StoreError,
    repos::{TestFileKey, latest_revision},
    stored_not_run,
};
use std::collections::{HashMap, HashSet};

fn numeric(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Real(_))
}

pub(super) fn notes(list: Vec<Value>) -> Vec<Value> {
    let mut topics = HashSet::new();
    let mut result = vec![];
    for mut note in list
        .into_iter()
        .rev()
        .filter(|n| {
            numeric(&n["at"])
                && n["text"].as_js_str().is_some()
                && (numeric(&n["revision"]) || n.get("revision") == Some(&Value::Null))
        })
        .take(20)
    {
        if let Some(topic) = note["topic"].as_js_str()
            && !topics.insert(topic.clone())
        {
            continue;
        }
        let sentence = note["text"]
            .as_str()
            .and_then(|s| s.strip_prefix("runner testFiles failed: "))
            .unwrap_or_default();
        let reason = stored_not_run(note.get("notRun"), &sentence.into());
        if let Value::Object(o) = &mut note {
            o.insert("notRun", reason);
        }
        result.push(note);
    }
    result.reverse();
    result
}
fn list(s: &Snapshot<'_>, key: &str) -> Result<Vec<Value>, StoreError> {
    Ok(match meta_json(s, key)? {
        Some(Value::Array(rows)) => rows,
        _ => vec![],
    })
}
fn evidence(s: &Snapshot<'_>, wt: &str) -> Result<Value, StoreError> {
    let line = s
        .meta(&format!("remote-summary:{wt}"))?
        .filter(|s| !s.is_empty());
    let notes = notes(list(s, &format!("notes.{wt}"))?);
    Ok(object!("remote" => line, "daemonNotes" => notes))
}

pub(super) fn selected_reasons(rows: &[Value], paths: &[&str]) -> Vec<Value> {
    let mut positions = HashMap::new();
    let mut reasons = vec![];
    for row in rows {
        let file = &row["testFile"];
        let (Some(project), Some(path), Some(sentence)) = (
            file["project"].as_js_str(),
            file["path"].as_str(),
            row["reason"].as_js_str(),
        ) else {
            continue;
        };
        if !paths.contains(&path)
            || !numeric(&row["at"])
            || !numeric(&row["revision"])
            || row["ran"].as_bool().is_none()
            || !matches!(row.get("key"), Some(Value::Null | Value::String(_)))
            || !row["samples"]
                .as_array()
                .is_some_and(|samples| samples.iter().all(|v| v.as_js_str().is_some()))
        {
            continue;
        }
        let i = *positions.entry((project, path)).or_insert_with(|| {
            reasons.push(None);
            reasons.len() - 1
        });
        reasons[i] = stored_not_run(row.get("notRun"), sentence);
    }
    reasons.into_iter().flatten().collect()
}

pub fn store_outage(
    s: &Snapshot<'_>,
    wt: &str,
    paths: &[&str],
    unlisted: bool,
) -> Result<Option<RemoteOutage>, StoreError> {
    let rows = list(s, &format!("unknown-files:{wt}"))?;
    let reasons = selected_reasons(&rows, paths);
    Ok(snapshot_outage(
        &evidence(s, wt)?,
        &reasons.iter().collect::<Vec<_>>(),
        unlisted,
    ))
}

pub fn listing_outage(
    s: &Snapshot<'_>,
    wt: &str,
    keys: &[TestFileKey],
    paths: &[&str],
) -> Result<Option<RemoteOutage>, StoreError> {
    // Any key implies testFilesListed. With no keys this explanation applies
    // even after a completed checkpoint; otherwise only a pending runner can qualify.
    if !keys.is_empty() {
        let latest = latest_revision(s, wt)?.map_or(0, |r| r.number);
        let refined = s
            .meta(&format!("refined.{wt}"))?
            .and_then(|s| s.trim().parse::<f64>().ok());
        if !refined.is_some_and(|r| r.fract() == 0. && r < latest as f64) {
            return Ok(None);
        }
    }
    store_outage(s, wt, paths, true)
}

pub fn stored_file_outage(
    s: &Snapshot<'_>,
    wt: &str,
    reason: &Value,
) -> Result<Option<FileOutage>, StoreError> {
    Ok(file_outage(&evidence(s, wt)?, reason))
}
