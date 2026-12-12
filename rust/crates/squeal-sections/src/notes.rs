//! The snapshot's `notes` (`snapshot()` in `src/core/status/snapshot.ts`): the worktree not
//! registered, no revision yet, and the recovered store's note (`recoveryNote`).

use squeal_json::{JsString, Value};
use squeal_store::repos::{latest_revision, worktree};
use squeal_store::{Snapshot, StoreError};

use squeal_zone::iso::iso_string;

/// `META_STORE_RECOVERED` (`src/core/store/open.ts`).
pub const META_STORE_RECOVERED: &str = "store.recovered";

/// The notes of `worktree_id`, in `snapshot()`'s order.
pub fn notes(s: &Snapshot<'_>, worktree_id: &str) -> Result<Vec<JsString>, StoreError> {
    let mut notes = Vec::new();
    if worktree(s, worktree_id)?.is_none() {
        notes.push("this worktree is not registered in the store; no daemon has run here".into());
    }
    if latest_revision(s, worktree_id)?.is_none() {
        notes.push("no revision recorded for this worktree yet".into());
    }
    if let Some(note) = recovery_note(s.meta(META_STORE_RECOVERED)?.as_deref()) {
        notes.push(note);
    }
    Ok(notes)
}

/// What found the fault, by the mark's `found` (`FINDERS`); `{at}` is when it was marked.
fn finder_text(finder: &str) -> Option<&'static str> {
    Some(match finder {
        "start" => "a daemon start's open of the store",
        "full-check" => "the full integrity check{at}",
        "daemon" => "a daemon's read or write of the store{at}",
        "hook" => "a hook's open, read or write of the store{at}",
        _ => return None,
    })
}

/// `Object.prototype`'s members: `FINDERS[finder]` finds one of them, which is no string, so
/// TypeScript's `by.replace` throws and the note falls back to the raw mark.
const PROTOTYPE_MEMBERS: [&str; 12] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

/// `recoveryNote(raw)`: spec 001 D12, "status says the baseline was lost".
pub fn recovery_note(raw: Option<&str>) -> Option<JsString> {
    let raw = raw?;
    let fallback = || {
        JsString::from(
            format!("store was recovered from corruption; the baseline was lost ({raw})").as_str(),
        )
    };
    let Ok(mark) = squeal_json::parse(raw) else {
        return Some(fallback());
    };
    // Destructuring `null` throws; any other value reads its members, a non-object none.
    if mark.is_null() {
        return Some(fallback());
    }
    let member = |key: &str| mark.as_object().and_then(|o| o.get(key));
    let date = |value: Option<&Value>| -> Result<String, ()> {
        match value.and_then(number) {
            Some(ms) => iso_string(ms).map(|t| format!(" at {t}")).map_err(|_| ()),
            None => Ok(String::new()),
        }
    };
    let Ok(when) = date(member("at")) else {
        return Some(fallback());
    };
    let found = member("found").filter(|v| !v.is_null());
    let full = member("check").and_then(Value::as_str) == Some("full");
    let finder: Option<Value> = match found {
        Some(value) => Some(value.clone()),
        None if full => Some(Value::from("full-check")),
        None => None,
    };
    let finder_name = finder.as_ref().and_then(Value::as_str);
    let by = match finder_name {
        Some(name) if PROTOTYPE_MEMBERS.contains(&name) => return Some(fallback()),
        Some(name) => finder_text(name),
        None => None,
    };
    let mark_at = if finder_name == Some("full-check") {
        member("checkedAt")
    } else {
        member("markedAt")
    };
    let marked = match mark_at.and_then(number) {
        Some(ms) if ms > 0.0 => match iso_string(ms) {
            Ok(t) => format!(" at {t}"),
            Err(_) => return Some(fallback()),
        },
        _ => String::new(),
    };
    let found_by = by.map_or(String::new(), |by| {
        format!(": {} found a fault", by.replacen("{at}", &marked, 1))
    });
    let mut note = JsString::from(
        format!("store was recovered from corruption{when}{found_by}; the baseline was lost")
            .as_str(),
    );
    // A JSON escape can give `movedTo` a lone surrogate, which the note keeps.
    if let Some(to) = member("movedTo").and_then(Value::as_js_str) {
        note.push_str(" (corrupt file moved to ");
        note.push_js(to);
        note.push_str(")");
    }
    Some(note)
}

/// A JSON number's value; `None` for any other value (`typeof v === "number"`).
pub(crate) fn number(value: &Value) -> Option<f64> {
    match value {
        #[allow(clippy::cast_precision_loss)]
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}
