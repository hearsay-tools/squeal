//! `statusSnapshotJson` (`src/cli/status-json.ts`): the snapshot as `status --json` prints it,
//! without `listingFailedNotRun`, `newestImport`, and every `notRun` member of `daemonNotes`,
//! `unknownTestFiles.files` and a runner standing of `outstanding`. Each spread keeps its key's
//! place, so the order is the snapshot's.

use squeal_json::{Object, Value};

/// The snapshot's JSON form; an unavailable result as it is.
pub fn status_snapshot_json(result: &Object) -> Object {
    if result.get("available").and_then(Value::as_bool) != Some(true) {
        return result.clone();
    }
    let mut out = Object::new();
    for (key, value) in result.iter() {
        let value = match key.to_string_lossy().as_ref() {
            "listingFailedNotRun" | "newestImport" => continue,
            "daemonNotes" => map_items(value, omit_not_run),
            "unknownTestFiles" => match value.as_object() {
                Some(unknown) => Value::Object(with(unknown, "files", |files| {
                    map_items(files, omit_not_run)
                })),
                None => value.clone(),
            },
            "outstanding" => map_items(value, omit_group_not_run),
            _ => value.clone(),
        };
        out.insert(key.clone(), value);
    }
    out
}

fn map_items(value: &Value, f: fn(&Value) -> Value) -> Value {
    match value.as_array() {
        Some(items) => Value::Array(items.iter().map(f).collect()),
        None => value.clone(),
    }
}

/// `omitNotRun`: the item without `notRun`.
fn omit_not_run(item: &Value) -> Value {
    match item.as_object() {
        Some(object) => Value::Object(without(object, "notRun")),
        None => item.clone(),
    }
}

/// `omitGroupNotRun`: a runner standing without `notRun`.
fn omit_group_not_run(group: &Value) -> Value {
    let Some(object) = group.as_object() else {
        return group.clone();
    };
    let runner = |standing: &Value| standing.get("kind").and_then(Value::as_str) == Some("runner");
    match object.get("standing") {
        Some(standing) if runner(standing) => Value::Object(with(object, "standing", omit_not_run)),
        _ => group.clone(),
    }
}

fn without(object: &Object, key: &str) -> Object {
    object
        .iter()
        .filter(|(k, _)| k.to_string_lossy() != key)
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

fn with(object: &Object, key: &str, f: impl Fn(&Value) -> Value) -> Object {
    object
        .iter()
        .map(|(k, v)| {
            let v = if k.to_string_lossy() == key {
                f(v)
            } else {
                v.clone()
            };
            (k.clone(), v)
        })
        .collect()
}
