//! `runtimeFiles` (`runtimeFilesStatus` in `src/core/status/runtime-files.ts`).

use std::collections::HashMap;

use squeal_json::{JsString, Object, Value};
use squeal_keys::js::sorted_unique;
use squeal_store::{Snapshot, StoreError};

use crate::inputs::RuntimePolicy;
use crate::keys::{TestFileKey, test_file_id};

/// `runtimePolicySignature(policy)` (`src/core/keys/runtime-applied.ts`): the configuration's
/// identity, whatever the order and duplicates of its rules. Strings sort by UTF-16 code units
/// ([`JsString`]'s order), lone surrogates kept; `JSON.stringify` writes those as `\ud800`, so
/// the signature itself is well-formed.
pub fn runtime_policy_signature(policy: &RuntimePolicy) -> String {
    let rules = policy.rules.iter().map(|rule| {
        let strings = |values: &[JsString]| {
            let mut set = values.to_vec();
            set.sort();
            set.dedup();
            Value::Array(set.into_iter().map(Value::from).collect())
        };
        let mut parts = vec![
            Value::from(&rule.project),
            strings(&rule.tests),
            strings(&rule.paths),
        ];
        if rule.created_by_run {
            let mut flag = Object::new();
            flag.insert("createdByRun", true);
            parts.push(Value::Object(flag));
        }
        squeal_json::to_string(&Value::Array(parts))
    });
    let rules = sorted_unique(rules).into_iter().map(Value::from).collect();
    squeal_json::to_string(&Value::Array(vec![
        Value::Array(rules),
        policy.inputs.clone(),
    ]))
}

/// `runtimeFilesStatus`: `{ runtimeFiles: { pending, readers, notes } }` while the policy names
/// runtime files or the applied record has readers; nothing otherwise.
pub fn runtime_files(
    s: &Snapshot<'_>,
    worktree_id: &str,
    keys: &[TestFileKey],
    policy: &RuntimePolicy,
) -> Result<Object, StoreError> {
    let mut out = Object::new();
    let applied = s
        .meta(&format!("runtimeFiles.{worktree_id}"))?
        .and_then(|raw| squeal_json::parse(&raw).ok())
        .filter(|v| {
            v.as_object().is_some()
                && v.get("signature").and_then(Value::as_js_str).is_some()
                && v.get("readers").and_then(Value::as_array).is_some()
                && v.get("notes").and_then(Value::as_array).is_some()
        });
    let readers: &[Value] = applied
        .as_ref()
        .and_then(|a| a.get("readers"))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice);
    if policy.rules.is_empty() && readers.is_empty() {
        return Ok(out);
    }
    let rows: HashMap<String, Option<&str>> = keys
        .iter()
        .map(|row| (row.id(), row.key.as_deref()))
        .collect();
    let signature = applied
        .as_ref()
        .and_then(|a| a.get("signature"))
        .and_then(Value::as_js_str);
    let pending = signature != Some(&JsString::from(runtime_policy_signature(policy)))
        || readers
            .iter()
            .any(|reader| !verified(reader) || !same_key(reader, &rows));
    let notes = applied
        .as_ref()
        .and_then(|a| a.get("notes"))
        .cloned()
        .unwrap_or(Value::Array(Vec::new()));
    let mut status = Object::new();
    status.insert("pending", pending);
    status.insert("readers", Value::Array(readers.to_vec()));
    status.insert("notes", notes);
    out.insert("runtimeFiles", status);
    Ok(out)
}

/// `reader.verified`'s truthiness.
fn verified(reader: &Value) -> bool {
    match reader.get("verified") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Int(n)) => *n != 0,
        Some(Value::Real(x)) => *x != 0.0 && !x.is_nan(),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}

/// `rows.get(testFileId(reader.testFile)) === reader.key`, `undefined` on either side equal only
/// to `undefined`. A reader without a string `project` and `path` matches no row (TypeScript
/// would key it by their text; Squeal writes none such).
fn same_key(reader: &Value, rows: &HashMap<String, Option<&str>>) -> bool {
    let file = reader.get("testFile");
    let member = |key: &str| file.and_then(|f| f.get(key)).and_then(Value::as_str);
    let row = match (member("project"), member("path")) {
        (Some(project), Some(path)) => rows.get(&test_file_id(project, path)),
        _ => None,
    };
    match (row, reader.get("key")) {
        (None, None) => true,
        (Some(None), Some(Value::Null)) => true,
        (Some(Some(key)), Some(Value::String(text))) => text.as_str() == Some(*key),
        _ => false,
    }
}
