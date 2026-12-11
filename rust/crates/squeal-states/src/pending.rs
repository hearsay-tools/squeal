//! `pendingRetries` (`pendingRetriesOf`, `src/core/retry/pending.ts`): the retry requests pending
//! at the worktree's current keys, one entry per test file.

use std::collections::HashMap;

use squeal_json::{Object, Value};

use crate::input::HostLoad;
use crate::model::{KeyRow, Phase, RunRecord};
use crate::retries::record_file;

/// `pendingRetriesOf(store, keys, load, runs).pendingRetries`; `None` when no request is pending
/// at a current key, and then the load is not read.
pub fn pending_retries(
    retries: &[Value],
    keys: &[KeyRow],
    load: &dyn Fn() -> HostLoad,
    runs: &[RunRecord],
) -> Option<Value> {
    let current: HashMap<String, Option<&str>> = keys
        .iter()
        .map(|k| (k.test_file.id(), k.key.as_deref()))
        .collect();
    let mut order: Vec<String> = Vec::new();
    let mut by_file: HashMap<String, Vec<&Value>> = HashMap::new();
    for record in retries {
        let Some(id) = record_file(record) else {
            continue;
        };
        let at_key = current.get(&id).copied().flatten();
        if !record["end"].is_null() || at_key.is_none_or(|key| record["key"] != key) {
            continue;
        }
        if !by_file.contains_key(&id) {
            order.push(id.clone());
        }
        by_file.entry(id).or_default().push(record);
    }
    if order.is_empty() {
        return None;
    }
    let running: Vec<String> = keys
        .iter()
        .filter(|k| k.pending == Some(Phase::Running))
        .map(|k| k.test_file.id())
        .collect();
    let listed: Vec<Value> = order
        .iter()
        .map(|id| {
            let mut entry = entry(&by_file[id]);
            // Row 011-27: its run is open while the live daemon's run holds the file.
            let run = running
                .contains(id)
                .then(|| {
                    runs.iter()
                        .find(|r| r.test_files.iter().any(|f| f.id() == *id))
                })
                .flatten();
            if let Some(run) = run {
                entry.insert("runningSince", run.started_at);
            }
            Value::Object(entry)
        })
        .collect();
    let HostLoad { one_minute, cpus } = load();
    Some(squeal_json::object! {
        "retries" => listed,
        "loadAverage" => one_minute.map_or(Value::Null, Value::from),
        "cpus" => cpus,
    })
}

/// `entry`: one file's pending requests, oldest first.
fn entry(records: &[&Value]) -> Object {
    let first = records[0];
    let mut o = Object::new();
    o.insert("testFile", first["testFile"].clone());
    let environment = records.iter().any(|r| r["reason"] == "environment");
    o.insert("reason", if environment { "environment" } else { "load" });
    if records.iter().any(|r| r["noResult"] == Value::Bool(true)) {
        o.insert("noResult", true);
    }
    o.insert("askedAt", first["askedAt"].clone());
    // `records.find((r) => r.claim !== null)?.claim?.worktreeId ?? null`.
    let claimed = records
        .iter()
        .find(|r| !r["claim"].is_null())
        .map(|r| r["claim"]["worktreeId"].clone())
        .unwrap_or(Value::Null);
    o.insert("claimedBy", claimed);
    o.insert("requests", records.len() as i64);
    if let Some(since) = gate_closed_since(records) {
        o.insert("gateClosedAt", since);
    }
    o
}

/// `gateClosedSince`: the earliest `gateClosedAt` among the records; `None` when none has one.
fn gate_closed_since(records: &[&Value]) -> Option<Value> {
    let time = |v: &Value| match v {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    };
    records
        .iter()
        .filter_map(|r| r.get("gateClosedAt"))
        .filter(|v| time(v).is_some())
        .min_by(|a, b| {
            time(a)
                .partial_cmp(&time(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .cloned()
}
