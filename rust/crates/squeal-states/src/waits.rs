//! What holds a retry's run that is queued and has not started (`retryWaitOf`,
//! `src/core/retry/waits.ts`), from the live daemon's open runs and its lanes' published activity.

use std::collections::HashMap;

use squeal_json::{Object, Value};

use crate::model::{RunRecord, TestFileRef};

/// `QueueReads`: what the live daemon recorded that a queued run waits on.
pub struct QueueReads<'a> {
    pub is_slow: &'a dyn Fn(&TestFileRef) -> bool,
    /// The slow tier's activity (`header.slowTier?.activity ?? null`).
    pub activity: Option<&'a Value>,
    pub runs: &'a [RunRecord],
    /// `groupOf`: the configured group's lane state (`GroupTierState`) that owns a file.
    pub group_of: &'a dyn Fn(&TestFileRef) -> Option<&'a Value>,
}

fn wait(kind: &str) -> Object {
    let mut o = Object::new();
    o.insert("kind", kind);
    o
}

fn wait_since(kind: &str, since: Value) -> Value {
    let mut o = wait(kind);
    o.insert("since", since);
    Value::Object(o)
}

/// `retryWaitOf(ref, reads)`.
pub fn retry_wait_of(file: &TestFileRef, reads: &QueueReads<'_>) -> Value {
    let id = file.id();
    let own = reads
        .runs
        .iter()
        .find(|run| run.test_files.iter().any(|f| f.id() == id));
    if let Some(own) = own {
        return wait_since("running", Value::Int(own.started_at));
    }
    if let Some(group) = (reads.group_of)(file) {
        return group_wait_of(group);
    }
    let fast_file = |f: &TestFileRef| !(reads.is_slow)(f) && (reads.group_of)(f).is_none();
    if !(reads.is_slow)(file) {
        let since = earliest(reads.runs, &|f| f.project == file.project && fast_file(f));
        return since.map_or_else(
            || Value::Object(wait("unknown")),
            |since| wait_since("tier", Value::Int(since)),
        );
    }
    let fast = earliest(reads.runs, &fast_file);
    let activity = reads.activity.filter(|a| !a.is_null());
    match activity.and_then(|a| a.get("kind")).and_then(Value::as_str) {
        Some("running") => {
            let since = activity.and_then(|a| a.get("since")).cloned();
            // `{ kind: "slow", since: activity.since }`: an absent `since` is left out.
            let mut o = wait("slow");
            if let Some(since) = since {
                o.insert("since", since);
            }
            return Value::Object(o);
        }
        Some("waiting") => {
            let activity = activity.expect("a waiting activity");
            let wait_for = activity.get("for");
            if wait_for.and_then(Value::as_str) == Some("fast") {
                return wait_since("fast", fast.map_or(Value::Null, Value::Int));
            }
            if wait_for.and_then(Value::as_str) == Some("slot")
                && let Some(slot) = activity.get("slot")
            {
                let mut o = wait("slot");
                o.insert("slot", slot.clone());
                return Value::Object(o);
            }
            let mut o = Object::new();
            if let Some(wait_for) = wait_for {
                o.insert("kind", wait_for.clone());
            }
            return Value::Object(o);
        }
        _ => {}
    }
    fast.map_or_else(
        || Value::Object(wait("unknown")),
        |since| wait_since("fast", Value::Int(since)),
    )
}

/// `earliest(runs, holds)`: the earliest start of an open run holding a file `holds` takes.
fn earliest(runs: &[RunRecord], holds: &dyn Fn(&TestFileRef) -> bool) -> Option<i64> {
    runs.iter()
        .filter(|run| run.test_files.iter().any(holds))
        .map(|run| run.started_at)
        .min()
}

/// `groupWaitOf`: a configured group's file, by its group and what its lane published.
fn group_wait_of(tier: &Value) -> Value {
    let activity = tier.get("activity").unwrap_or(&Value::Null);
    let lane = match activity {
        Value::Null => Value::Null,
        a if a.get("kind").and_then(Value::as_str) == Some("running") => {
            let mut o = wait("running");
            if let Some(since) = a.get("since") {
                o.insert("since", since.clone());
            }
            Value::Object(o)
        }
        a => a.clone(),
    };
    let mut o = wait("group");
    let field = |key: &str| tier.get(key).cloned();
    for (key, value) in [
        ("group", field("name")),
        ("at", field("at")),
        ("after", field("after")),
    ] {
        if let Some(value) = value {
            o.insert(key, value);
        }
    }
    o.insert("lane", lane);
    Value::Object(o)
}

/// `groupLanesOf(tiers, ownerOf)`: each configured group's lane state, by its name.
pub fn group_lanes(tiers: Option<&Value>) -> HashMap<String, &Value> {
    let mut by_name = HashMap::new();
    for tier in tiers.and_then(Value::as_array).into_iter().flatten() {
        if let Some(name) = tier.get("name").and_then(Value::as_str) {
            by_name.insert(name.to_owned(), tier);
        }
    }
    by_name
}
