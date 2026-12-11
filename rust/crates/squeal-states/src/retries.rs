//! The kept retry requests (`readRetries`, `src/core/retry/records.ts`), as stored: each is a
//! record `isRecord` accepts, read as the plain JSON object TypeScript reads.

use squeal_json::Value;
use squeal_store::{Snapshot, StoreError};

use crate::model::TestFileRef;
use crate::reads::meta_json;

/// `RETRY_REASONS`.
const REASONS: [&str; 2] = ["load", "environment"];

/// `readRetries`: the records of the `retries` meta row that hold a request's shape.
pub fn read_retries(s: &Snapshot<'_>) -> Result<Vec<Value>, StoreError> {
    Ok(match meta_json(s, "retries")? {
        Some(Value::Array(items)) => items.into_iter().filter(is_record).collect(),
        _ => Vec::new(),
    })
}

fn is_text(value: Option<&Value>) -> bool {
    value.and_then(Value::as_js_str).is_some()
}

fn is_number(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Int(_) | Value::Real(_)))
}

/// `typeof v === "object"`, `null` included.
fn is_object_or_null(value: Option<&Value>) -> bool {
    matches!(
        value,
        Some(Value::Null | Value::Object(_) | Value::Array(_))
    )
}

/// `isRecord` of `records.ts`.
fn is_record(value: &Value) -> bool {
    if !matches!(value, Value::Object(_)) {
        return false;
    }
    let file = value.get("testFile");
    matches!(file, Some(Value::Object(_) | Value::Array(_)))
        && is_text(file.and_then(|f| f.get("project")))
        && is_text(file.and_then(|f| f.get("path")))
        && is_text(value.get("id"))
        && is_text(value.get("key"))
        && is_text(value.get("session"))
        && value
            .get("reason")
            .and_then(Value::as_str)
            .is_some_and(|r| REASONS.contains(&r))
        && is_number(value.get("askedAt"))
        && is_text(value.get("askedIn"))
        && is_object_or_null(value.get("claim"))
        && is_object_or_null(value.get("end"))
}

/// A record's `testFileId`; `None` for a path that is not well-formed text.
pub fn record_file(record: &Value) -> Option<String> {
    let file = record.get("testFile")?;
    Some(TestFileRef::new(file.get("project")?.as_str()?, file.get("path")?.as_str()?).id())
}

/// `retriesAt(records, testFile, key)`: oldest first.
pub fn retries_at<'r>(records: &'r [Value], file: &str, key: &str) -> Vec<&'r Value> {
    records
        .iter()
        .filter(|r| r["key"] == key && record_file(r).as_deref() == Some(file))
        .collect()
}

/// `retryFactOf`: the newest request that is not a no-result one, as `{ reason, outcome }`.
pub fn retry_fact(records: &[&Value]) -> Option<Value> {
    let newest = records
        .iter()
        .filter(|r| r.get("noResult").and_then(Value::as_bool) != Some(true))
        .next_back()?;
    // `newest.end?.outcome ?? "pending"`: `end` is `null` or an object.
    let outcome = newest
        .get("end")
        .and_then(|end| end.get("outcome"))
        .filter(|o| !o.is_null())
        .cloned();
    Some(squeal_json::object! {
        "reason" => newest["reason"].clone(),
        "outcome" => outcome.unwrap_or_else(|| Value::from("pending")),
    })
}
