//! `squealMismatchOf` (`src/core/status/squeal-mismatch.ts`, spec 018 D21) over
//! `readSquealMismatch` (`src/core/shared/refused.ts`): CI's export refused for another key
//! format, while the record holds.

use squeal_json::{Object, Value};
use squeal_store::{Snapshot, StoreError};

use super::js::number_of;

/// `KEY_FORMAT_VERSION` (`src/core/keys/key-format.ts`).
pub const KEY_FORMAT_VERSION: i64 = 21;

/// The snapshot's `shared.squeal` part: `{ squeal }` while this Squeal's format is the refusing
/// daemon's and CI's differs; empty otherwise.
pub fn squeal_mismatch_of(s: &Snapshot<'_>, worktree_id: &str) -> Result<Object, StoreError> {
    let mut out = Object::new();
    let Some(m) = read_squeal_mismatch(s, worktree_id)? else {
        return Ok(out);
    };
    #[allow(clippy::cast_precision_loss)]
    let ours = KEY_FORMAT_VERSION as f64;
    let format = |build: &Value| number_of(&build["keyFormat"]);
    #[allow(clippy::float_cmp)]
    if format(&m["here"]) != Some(ours) || format(&m["ci"]) == Some(ours) {
        return Ok(out);
    }
    out.insert("squeal", m);
    Ok(out)
}

/// `readSquealMismatch`: the record rebuilt as `{ ci, here, commit, at }`, or `None`.
fn read_squeal_mismatch(s: &Snapshot<'_>, worktree_id: &str) -> Result<Option<Value>, StoreError> {
    let Some(raw) = s.meta(&format!("shared-refused:{worktree_id}"))? else {
        return Ok(None);
    };
    let Ok(Value::Object(value)) = squeal_json::parse(&raw) else {
        return Ok(None);
    };
    let (Some(ci), Some(here)) = (
        value.get("ci").and_then(build_of),
        value.get("here").and_then(build_of),
    ) else {
        return Ok(None);
    };
    let commit = value.get("commit").filter(|c| c.as_js_str().is_some());
    let at = value.get("at").filter(|a| number_of(a).is_some());
    let (Some(commit), Some(at)) = (commit, at) else {
        return Ok(None);
    };
    Ok(Some(squeal_json::object! {
        "ci" => ci,
        "here" => here,
        "commit" => commit.clone(),
        "at" => at.clone(),
    }))
}

/// `buildOf`: `{ version, keyFormat }` of a record's build.
fn build_of(value: &Value) -> Option<Value> {
    let build = value.as_object()?;
    let version = build.get("version").filter(|v| v.as_js_str().is_some())?;
    let key_format = build.get("keyFormat").filter(|v| number_of(v).is_some())?;
    Some(squeal_json::object! { "version" => version.clone(), "keyFormat" => key_format.clone() })
}
