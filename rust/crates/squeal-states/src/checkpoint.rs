//! The checkpoint in progress (`readCheckpointProgress`, `src/core/scheduler/checkpoint-progress.ts`;
//! `openCheckpoint`, `src/core/status/snapshot.ts`).

use squeal_json::{Object, Value};
use squeal_store::{Snapshot, StoreError};

use crate::input::DaemonView;
use crate::reads::{checkpoint_by_id, meta_key};

/// `readCheckpointProgress`: the stored progress as parsed, every key kept; `None` when there is
/// none or it is not one.
pub fn read_progress(s: &Snapshot<'_>, wt: &str) -> Result<Option<Value>, StoreError> {
    let Some(raw) = s.meta(&meta_key("checkpoint.", wt))? else {
        return Ok(None);
    };
    if !raw.starts_with('{') {
        return Ok(None);
    }
    let Ok(value) = squeal_json::parse(&raw) else {
        return Ok(None);
    };
    let numeric = |key: &str| matches!(value.get(key), Some(Value::Int(_) | Value::Real(_)));
    let valid = value.get("id").and_then(Value::as_js_str).is_some()
        && ["revision", "startedAt", "done", "total"]
            .iter()
            .all(|k| numeric(k))
        && (value["kind"] == "run-all" || value["kind"] == "baseline")
        && match value.get("owed") {
            None => true,
            Some(owed) => ["ids", "remaining", "strict"]
                .iter()
                .all(|k| owed.get(k).and_then(Value::as_array).is_some()),
        };
    Ok(valid.then_some(value))
}

/// `openCheckpoint`: the checkpoint in progress while a daemon validates and its row is open, or
/// the one a stopped daemon owes; `None` otherwise.
pub fn open_checkpoint(
    s: &Snapshot<'_>,
    wt: &str,
    daemon: &DaemonView,
) -> Result<Option<Value>, StoreError> {
    let Some(Value::Object(progress)) = read_progress(s, wt)? else {
        return Ok(None);
    };
    let mut rest = Object::new();
    for (key, value) in progress.iter() {
        if key.as_str() != Some("owed") {
            rest.insert(key.clone(), value.clone());
        }
    }
    if progress.get("owed").is_some() {
        if daemon.alive() {
            return Ok(None);
        }
        rest.insert("owed", true);
        return Ok(Some(Value::Object(rest)));
    }
    let id = progress.get("id").and_then(Value::as_str).unwrap_or("");
    let open = checkpoint_by_id(s, id)?.is_some_and(|(record, _)| record.end.is_none());
    if !daemon.alive() || !open {
        return Ok(None);
    }
    rest.insert("owed", false);
    Ok(Some(Value::Object(rest)))
}
