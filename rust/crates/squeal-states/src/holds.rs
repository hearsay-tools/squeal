//! `holds` (`readHolds`, `src/core/status/holds.ts`): the merge hold the live daemon published,
//! then each command hold by start, each holder's processes judged by the probes.

use squeal_json::{Object, Value};
use squeal_store::{Snapshot, StoreError};

use crate::input::{HarnessProcess, Probes};
use crate::reads::{meta_json, meta_key};

fn is_number(value: &Value) -> bool {
    matches!(value, Value::Int(_) | Value::Real(_))
}

fn as_f64(value: &Value) -> f64 {
    match value {
        Value::Int(n) => *n as f64,
        Value::Real(x) => *x,
        _ => f64::NAN,
    }
}

/// `toHarness`: `{ pid: number, startTime: number, pidNamespace: string }`.
fn to_harness(value: &Value) -> Option<HarnessProcess> {
    let Value::Object(_) = value else { return None };
    let pid = &value["pid"];
    let valid = is_number(pid)
        && is_number(&value["startTime"])
        && value["pidNamespace"].as_js_str().is_some();
    valid.then(|| HarnessProcess {
        pid: crate::model::number(pid).unwrap_or(-1),
        record: squeal_json::object! {
            "pid" => pid.clone(),
            "startTime" => value["startTime"].clone(),
            "pidNamespace" => value["pidNamespace"].clone(),
        },
    })
}

/// `isCommandHold`.
fn is_command_hold(entry: &Value) -> bool {
    let process = |key: &str| match entry.get(key) {
        Some(Value::Null) => true,
        Some(value) => to_harness(value).is_some(),
        None => false,
    };
    matches!(entry, Value::Object(_))
        && entry["token"].as_js_str().is_some()
        && is_number(&entry["since"])
        && is_number(&entry["until"])
        && entry["command"].as_js_str().is_some()
        && process("wrapper")
        && process("child")
}

/// `readMergeHold`: the row is trusted only when written since the live daemon started.
fn merge_hold(s: &Snapshot<'_>, wt: &str, started_at: i64) -> Result<Option<Value>, StoreError> {
    let Some(row @ Value::Object(_)) = meta_json(s, &meta_key("merge-hold:", wt))? else {
        return Ok(None);
    };
    let since = &row["since"];
    if row["v"] != 1 || !is_number(since) || as_f64(since) < started_at as f64 {
        return Ok(None);
    }
    let (Value::Array(paths), true, true) = (
        &row["paths"],
        is_number(&row["revision"]),
        is_number(&row["count"]),
    ) else {
        return Ok(None);
    };
    let paths: Vec<Value> = paths
        .iter()
        .filter(|p| p.as_js_str().is_some())
        .cloned()
        .collect();
    let count = &row["count"];
    let listed = paths.len() as f64;
    let path_count = if as_f64(count) >= listed {
        count.clone()
    } else {
        Value::from(paths.len() as i64)
    };
    Ok(Some(squeal_json::object! {
        "cause" => "merge",
        "since" => since.clone(),
        "revision" => row["revision"].clone(),
        "paths" => paths,
        "pathCount" => path_count,
    }))
}

/// `readHolds(store, worktree, daemon, now, namespace)`; `started_at` is `liveStartedAt`, the
/// live daemon's start, `None` when no daemon is alive. Empty without a worktree row.
pub fn read_holds(
    s: &Snapshot<'_>,
    wt: &str,
    started_at: Option<i64>,
    now: i64,
    probes: &dyn Probes,
) -> Result<Vec<Value>, StoreError> {
    let mut holds = Vec::new();
    if let Some(started) = started_at
        && let Some(merge) = merge_hold(s, wt, started)?
    {
        holds.push(merge);
    }
    let mut entries: Vec<Value> = match meta_json(s, &meta_key("command-hold:", wt))? {
        Some(row @ Value::Object(_)) if row["v"] == 1 => match &row["entries"] {
            Value::Array(entries) => entries
                .iter()
                .filter(|e| is_command_hold(e))
                .cloned()
                .collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    // `.sort((a, b) => a.since - b.since)`: stable.
    entries.sort_by(|a, b| {
        as_f64(&a["since"])
            .partial_cmp(&as_f64(&b["since"]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for entry in &entries {
        holds.push(Value::Object(command_hold(entry, now, probes)));
    }
    Ok(holds)
}

fn command_hold(entry: &Value, now: i64, probes: &dyn Probes) -> Object {
    let recorded: Vec<HarnessProcess> = ["wrapper", "child"]
        .iter()
        .filter_map(|key| to_harness(&entry[*key]))
        .collect();
    let gone = !recorded.is_empty() && recorded.iter().all(|p| probes.harness_gone(p));
    let pid = [&entry["child"], &entry["wrapper"]]
        .into_iter()
        .map(|p| &p["pid"])
        .find(|pid| !pid.is_null())
        .cloned()
        .unwrap_or(Value::Null);
    let mut o = Object::new();
    o.insert("cause", "command");
    o.insert("since", entry["since"].clone());
    o.insert("command", entry["command"].clone());
    o.insert("pid", pid);
    o.insert("until", entry["until"].clone());
    if gone {
        o.insert("gone", true);
    }
    if as_f64(&entry["until"]) <= now as f64 {
        o.insert("expired", true);
    }
    // `placedAsRead`: a placement only as `local` or `remote`, a machine id only beside `remote`.
    let placement = entry["placement"]
        .as_str()
        .filter(|p| *p == "local" || *p == "remote");
    if let Some(placement) = placement {
        o.insert("placement", placement);
        let machine = &entry["remoteMachineId"];
        if placement == "remote" && machine.as_js_str().is_some() {
            o.insert("remoteMachineId", machine.clone());
        }
    }
    o
}
