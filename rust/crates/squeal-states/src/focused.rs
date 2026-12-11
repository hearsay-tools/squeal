//! `focused` (`readStatusFocused`, `src/core/status/focused.ts`): the worktree's focused runs,
//! never counted, each with its file's phase. A run's fields are given as stored: TypeScript
//! checks only some of them (`isFocusedRun`) and spreads the rest, an absent one left out.

use std::collections::HashMap;

use squeal_json::{JsString, Object, Value};
use squeal_store::{Snapshot, StoreError};

use crate::counts::PendingPhases;
use crate::js::around;
use crate::model::{KeyRow, TestFileRef};
use crate::reads::{meta_json, meta_key};
use crate::results::results_by_key;

/// `isFocusedRun`.
fn is_focused_run(run: &Value) -> bool {
    let file = &run["testFile"];
    file["project"].as_js_str().is_some()
        && file["path"].as_js_str().is_some()
        && run["key"].as_js_str().is_some()
        && matches!(run["revision"], Value::Int(_) | Value::Real(_))
        && run["runId"].as_js_str().is_some()
        && matches!(run["texts"], Value::Array(_))
        && matches!(run["checks"], Value::Array(_))
}

fn file_of(run: &Value) -> Option<TestFileRef> {
    TestFileRef::from_json(&run["testFile"])
}

/// `readStatusFocused(store, worktreeId, phases)`.
pub fn read_focused(
    s: &Snapshot<'_>,
    wt: &str,
    keys: &[KeyRow],
    phases: &PendingPhases,
) -> Result<Vec<Value>, StoreError> {
    let runs: Vec<Value> = match meta_json(s, &meta_key("focused:", wt))? {
        Some(Value::Array(items)) => items.into_iter().filter(is_focused_run).collect(),
        _ => Vec::new(),
    };
    // `new Map(runs.map(...))`: the last run of a file stands for it.
    let mut by_file: HashMap<String, &Value> = HashMap::new();
    for run in &runs {
        if let Some(file) = file_of(run) {
            by_file.insert(file.id(), run);
        }
    }
    let key_of: HashMap<String, Option<&str>> = keys
        .iter()
        .map(|k| (k.test_file.id(), k.key.as_deref()))
        .collect();
    let mut out = Vec::new();
    for listed in &runs {
        let Some(file) = file_of(listed) else {
            continue;
        };
        let id = file.id();
        let run = by_file[&id];
        let key = key_of.get(&id).copied().flatten();
        let stored = match key {
            Some(key) => !results_by_key(s, key)?.is_empty(),
            None => false,
        };
        let applies = key.is_some_and(|key| run["key"] == key) && !stored;
        let mut entry = status_focused(run, applies);
        let phase = phases
            .iter()
            .find(|(f, _, _)| *f == id)
            .map(|(_, _, p)| p.as_str());
        entry.insert("phase", phase);
        out.push(Value::Object(entry));
    }
    Ok(out)
}

/// `statusFocusedOf(run, applies)`.
fn status_focused(run: &Value, applies: bool) -> Object {
    let mut o = Object::new();
    let copy = |o: &mut Object, key: &str| {
        if let Some(value) = run.get(key) {
            o.insert(key, value.clone());
        }
    };
    for key in [
        "testFile",
        "key",
        "revision",
        "texts",
        "runId",
        "logDir",
        "startedAt",
        "endedAt",
    ] {
        copy(&mut o, key);
    }
    o.insert("durationMs", duration(run));
    for key in ["end", "reason", "collected", "matched"] {
        copy(&mut o, key);
    }
    let checks = run["checks"].as_array().map_or_else(Vec::new, |checks| {
        checks
            .iter()
            .map(|c| Value::Object(focused_check(c)))
            .collect()
    });
    o.insert("checks", checks);
    copy(&mut o, "more");
    if let Some(outcomes) = counts_of(&run["outcomes"]) {
        o.insert("outcomes", outcomes);
    }
    o.insert("applies", applies);
    o
}

/// `run.endedAt === null ? null : Math.max(0, run.endedAt - run.startedAt)`; `NaN` writes `null`.
fn duration(run: &Value) -> Value {
    let time = |v: &Value| match v {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    };
    match (
        &run["endedAt"],
        time(&run["endedAt"]),
        time(&run["startedAt"]),
    ) {
        (Value::Null, _, _) if run.get("endedAt").is_some() => Value::Null,
        (_, Some(ended), Some(started)) => {
            let ms = (ended - started).max(0.0);
            if ms.fract() == 0.0 && ms.abs() < 9e15 {
                Value::Int(ms as i64)
            } else {
                Value::Real(ms)
            }
        }
        _ => Value::Null,
    }
}

/// `focusedCheckOf`: the check with its printed name.
fn focused_check(c: &Value) -> Object {
    let mut o = Object::new();
    if let Some(check) = c.get("check") {
        o.insert("check", check.clone());
    }
    o.insert("name", format_check(&c["check"]));
    for key in ["outcome", "durationMs", "summary", "location"] {
        if let Some(value) = c.get(key) {
            o.insert(key, value.clone());
        }
    }
    o
}

/// `formatCheck`.
fn format_check(check: &Value) -> JsString {
    let text = |key: &str| check[key].as_js_str().cloned().unwrap_or_default();
    let project = text("project");
    let mut out = if project.is_empty() {
        JsString::new()
    } else {
        around("[", &project, "] ")
    };
    let path = text("testPath");
    out.push_js(&path);
    match check["kind"].as_str() {
        Some("setup") if path.is_empty() => out.push_str("(global setup)"),
        Some("setup") => out.push_str(" (global setup)"),
        Some("test") => {
            out.push_str(" > ");
            out.push_js(&text("fullName"));
        }
        _ => out.push_str(" (file-level)"),
    }
    out
}

/// `countsOf`: `{ pass, fail, skip }` when each is a whole number, not negative.
fn counts_of(outcomes: &Value) -> Option<Value> {
    let whole = |v: &Value| match v {
        Value::Int(n) => *n >= 0,
        Value::Real(x) => x.fract() == 0.0 && *x >= 0.0,
        _ => false,
    };
    let [pass, fail, skip] = ["pass", "fail", "skip"].map(|k| outcomes.get(k).cloned());
    match (pass, fail, skip) {
        (Some(pass), Some(fail), Some(skip)) if whole(&pass) && whole(&fail) && whole(&skip) => {
            Some(squeal_json::object! { "pass" => pass, "fail" => fail, "skip" => skip })
        }
        _ => None,
    }
}
