//! The lint pass's records in the lint store's `meta` table, read as `src/core/lint/pass/records.ts`,
//! `moment.ts` and `cpu-wait.ts` read them: a value that does not parse, or has another shape, reads
//! as absent.

use std::collections::HashSet;

use squeal_json::{JsString, Value};
use squeal_store::{Snapshot, StoreError};

/// The lint tools, ESLint's first (`TOOLS`).
pub const TOOLS: [&str; 2] = ["eslint", "oxlint"];

/// `SLOT_WAITER_FRESH_MS` (`src/core/slow/slot-files.ts`): a wait record older than this is a pass
/// that stopped looking.
pub const SLOT_WAITER_FRESH_MS: f64 = 30_000.0;

/// `lintScope`: each tool's records' scope, the worktree's own id for ESLint.
pub fn scopes(worktree_id: &str) -> [(&'static str, String); 2] {
    TOOLS.map(|tool| {
        let scope = if tool == "eslint" {
            worktree_id.to_owned()
        } else {
            format!("{worktree_id}:{tool}")
        };
        (tool, scope)
    })
}

/// `typeof value === "number"`, as a double.
pub fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// The meta value at `key` (`meta.get`).
pub fn meta(lint: &Snapshot<'_>, key: &str) -> Result<Option<String>, StoreError> {
    lint.meta(key)
}

/// `parse`: the value at `key` as JSON; `None` when absent or not JSON.
fn parsed(lint: &Snapshot<'_>, key: &str) -> Result<Option<Value>, StoreError> {
    Ok(meta(lint, key)?.and_then(|text| squeal_json::parse(&text).ok()))
}

/// `readCursor(meta, scope) !== null`: `{ revision: number, environment: string }`.
pub fn has_cursor(lint: &Snapshot<'_>, scope: &str) -> Result<bool, StoreError> {
    let raw = parsed(lint, &format!("lint-cursor:{scope}"))?;
    Ok(raw.is_some_and(|raw| {
        raw.get("revision").and_then(number).is_some()
            && raw.get("environment").and_then(Value::as_js_str).is_some()
    }))
}

/// `readKeying(meta, worktreeId)?.transition`: the cut of the last first or config keying.
pub fn keying_transition(
    lint: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<Option<f64>, StoreError> {
    let Some(raw) = parsed(lint, &format!("lint-keying:{worktree_id}"))? else {
        return Ok(None);
    };
    let field = |name: &str| raw.get(name).and_then(number);
    let numbers = ["seq", "revision", "at"].iter().all(|n| field(n).is_some());
    let mode = raw.get("mode").and_then(Value::as_str);
    if !numbers || !matches!(mode, Some("first" | "config")) {
        return Ok(None);
    }
    Ok(field("transition"))
}

/// `readQuiet` (`readPaths`): the string items of a JSON array, for membership of state paths.
/// A path is SQLite TEXT, always well-formed, so an item with a lone surrogate (left out here)
/// equals none of them, as in TypeScript.
pub fn quiet(lint: &Snapshot<'_>, scope: &str) -> Result<HashSet<String>, StoreError> {
    Ok(match parsed(lint, &format!("lint-quiet:{scope}"))? {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .collect(),
        _ => HashSet::new(),
    })
}

/// `readBlobs(meta, releaseKey(scope))`'s paths: the keys of a JSON object with a string value,
/// for membership of state paths. A key with a lone surrogate equals no path (SQLite TEXT is
/// well-formed), so it is left out rather than read as U+FFFD, which a path may hold.
fn released(lint: &Snapshot<'_>, scope: &str) -> Result<HashSet<String>, StoreError> {
    Ok(match parsed(lint, &format!("lint-release:{scope}"))? {
        Some(Value::Object(object)) => object
            .iter()
            .filter(|(_, value)| value.as_js_str().is_some())
            .filter_map(|(key, _)| key.as_str().map(str::to_owned))
            .collect(),
        _ => HashSet::new(),
    })
}

/// A lint group's hold of a tool (`HeldBy`): the group, a JavaScript string (lone surrogates
/// kept), and its moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub group: JsString,
    pub at: String,
}

const MOMENTS: [&str; 4] = ["pause", "stop", "commit", "manual"];

/// `readHeld`: `{ group, at }` with a known moment, else the raw text as a group at `commit`.
pub fn held(lint: &Snapshot<'_>, scope: &str) -> Result<Option<Held>, StoreError> {
    let Some(raw) = meta(lint, &format!("lint-held:{scope}"))? else {
        return Ok(None);
    };
    if let Ok(value) = squeal_json::parse(&raw)
        && let Some(group) = value.get("group").and_then(Value::as_js_str)
        && let Some(at) = value.get("at").and_then(Value::as_str)
        && MOMENTS.contains(&at)
    {
        return Ok(Some(Held {
            group: group.clone(),
            at: at.to_owned(),
        }));
    }
    Ok(Some(Held {
        group: JsString::from(raw),
        at: "commit".to_owned(),
    }))
}

/// `heldOf(meta, scope, which)`: whether the scope's hold, when `which` picks it, keeps `path`
/// from linting: no release names the path.
pub struct HeldPaths {
    held: bool,
    released: HashSet<String>,
}

impl HeldPaths {
    pub fn of(
        lint: &Snapshot<'_>,
        scope: &str,
        which: impl Fn(&Held) -> bool,
    ) -> Result<Self, StoreError> {
        let held = held(lint, scope)?.is_some_and(|h| which(&h));
        let released = if held {
            released(lint, scope)?
        } else {
            HashSet::new()
        };
        Ok(Self { held, released })
    }

    pub fn holds(&self, path: &str) -> bool {
        self.held && !self.released.contains(path)
    }
}

/// `pauseReleases`: the agent's pause releases a group at `pause` or `stop`.
pub fn pause_releases(at: &str) -> bool {
    at == "pause" || at == "stop"
}

/// `LintCpuWait`: the stored `since`, `busy` and `limit` values and the cause.
#[derive(Debug, Clone, PartialEq)]
pub struct CpuWait {
    pub since: Value,
    pub busy: Value,
    pub limit: Value,
    pub cause: &'static str,
}

/// `readCpuWait(meta, scope, now)`: the scope's wait as of `now_ms`; `None` without one, or one
/// last written more than `SLOT_WAITER_FRESH_MS` before `now_ms`.
pub fn cpu_wait(
    lint: &Snapshot<'_>,
    scope: &str,
    now_ms: f64,
) -> Result<Option<CpuWait>, StoreError> {
    let Some(r) = parsed(lint, &format!("lint-cpu-wait:{scope}"))? else {
        return Ok(None);
    };
    // `r.busy` on a `null` record throws in TypeScript, and the catch reads no wait.
    if r.is_null() {
        return Ok(None);
    }
    let (Some(since), Some(at), Some(limit)) = (
        r.get("since").filter(|v| number(v).is_some()),
        r.get("at").and_then(number),
        r.get("limit").filter(|v| number(v).is_some()),
    ) else {
        return Ok(None);
    };
    // A missing `busy` is `undefined`, neither `null` nor a number.
    let Some(busy) = r.get("busy").filter(|v| v.is_null() || number(v).is_some()) else {
        return Ok(None);
    };
    let busy = busy.clone();
    if now_ms - at > SLOT_WAITER_FRESH_MS {
        return Ok(None);
    }
    let cause = match r.get("cause").and_then(Value::as_str) {
        Some("share") => "share",
        Some("queue") => "queue",
        _ => "ceiling",
    };
    Ok(Some(CpuWait {
        since: since.clone(),
        busy,
        limit: limit.clone(),
        cause,
    }))
}
