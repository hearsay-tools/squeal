//! The live daemon's `yields` row (`readYieldRow`, `src/core/scheduler/yield-row.ts`;
//! `publishedYieldRow`, `yields.ts`) and what a pending file's standing gains from it
//! (`withYieldFacts`, `src/core/status/standing-yields.ts`; `overrunOf`, `overrun-facts.ts`).

use std::collections::HashMap;

use squeal_json::{Object, Value};
use squeal_store::{Snapshot, StoreError};

use crate::js::{age, entries_of, is_num, is_object, is_text, kind, less, num, values_of};
use crate::model::{RunRecord, TestFileRef};
use crate::reads::meta_key;

/// `YieldRow`: what the daemon published, each entry as stored; empty is `NO_YIELD_ROW`.
#[derive(Debug, Default)]
pub struct YieldRow {
    pub tiers: HashMap<String, Object>,
    pub ended: HashMap<String, Value>,
    pub ended_files: HashMap<String, Vec<TestFileRef>>,
    pub last: Option<Object>,
    pub lanes: Vec<TestFileRef>,
    pub overruns: HashMap<String, Object>,
}

/// `liveYieldRow`: the live daemon's row; empty with none live (`started_at` `None`).
pub fn live_yield_row(
    s: &Snapshot<'_>,
    wt: &str,
    started_at: Option<i64>,
) -> Result<YieldRow, StoreError> {
    let Some(started) = started_at else {
        return Ok(YieldRow::default());
    };
    let raw = s.meta(&meta_key("yields:", wt))?;
    Ok(raw
        .and_then(|raw| squeal_json::parse(&raw).ok())
        .map(|row| read_yield_row(&row, started))
        .unwrap_or_default())
}

/// `readYieldRow` of a row that parsed.
fn read_yield_row(row: &Value, started: i64) -> YieldRow {
    let Some(at) = row.get("at").filter(|at| num(at).is_some()) else {
        return YieldRow::default();
    };
    if less(at, &Value::Int(started)) || !is_object(row.get("tiers")) {
        return YieldRow::default();
    }
    let kept = |key: &str, keep: &dyn Fn(&Value) -> bool| -> Vec<(String, Value)> {
        entries_of(row.get(key))
            .into_iter()
            .filter(|(_, v)| keep(v))
            .map(|(k, v)| (k, v.clone()))
            .collect()
    };
    let objects = |entries: Vec<(String, Value)>| -> HashMap<String, Object> {
        entries
            .into_iter()
            .filter_map(|(k, v)| Some((k, v.as_object()?.clone())))
            .collect()
    };
    YieldRow {
        tiers: objects(kept("tiers", &is_yield)),
        ended: kept("ended", &is_count).into_iter().collect(),
        ended_files: kept("endedFiles", &is_refs)
            .into_iter()
            .map(|(k, v)| (k, refs(&v)))
            .collect(),
        last: row
            .get("last")
            .filter(|v| is_last_yield(v))
            .and_then(Value::as_object)
            .cloned(),
        // Read as values: a lane's name is never looked up, so its key may hold a lone surrogate.
        lanes: values_of(row.get("lanes"))
            .into_iter()
            .filter(|v| is_ref(v))
            .filter_map(TestFileRef::from_json)
            .collect(),
        overruns: objects(kept("overruns", &is_overrun)),
    }
}

fn refs(value: &Value) -> Vec<TestFileRef> {
    value
        .as_array()
        .map(|items| items.iter().filter_map(TestFileRef::from_json).collect())
        .unwrap_or_default()
}

/// `isCount`: a whole number, not below 0.
fn is_count(value: &Value) -> bool {
    num(value).is_some_and(|x| x.fract() == 0.0 && x >= 0.0)
}

fn is_yield(value: &Value) -> bool {
    if !is_object(Some(value)) {
        return false;
    }
    match value.get("kind").and_then(Value::as_str) {
        Some("remainder") => is_num(value.get("remainderMs")),
        Some("overrun") => is_num(value.get("yieldsAt")),
        Some(k) => ["yields", "cut", "turn", "runner", "named"].contains(&k),
        None => false,
    }
}

fn is_last_yield(value: &Value) -> bool {
    let at = |key: &str| value.get(key);
    is_object(Some(value))
        && is_num(at("at"))
        && is_text(at("runId"))
        && matches!(
            at("to").and_then(Value::as_str),
            Some("edit" | "promoted" | "runner")
        )
        && matches!(
            at("rule").and_then(Value::as_str),
            Some("remainder" | "overrun")
        )
        && is_num(at("remainderMs"))
        && is_text(at("lane"))
        && at("files").is_some_and(is_refs)
        && is_num(at("runStartedAt"))
        && at("runEndedAt").is_some_and(|v| v.is_null() || num(v).is_some())
}

fn is_refs(value: &Value) -> bool {
    value
        .as_array()
        .is_some_and(|items| items.iter().all(is_ref))
}

fn is_ref(value: &Value) -> bool {
    is_object(Some(value)) && is_text(value.get("project")) && is_text(value.get("path"))
}

fn is_overrun(value: &Value) -> bool {
    let at = |key: &str| value.get(key);
    is_object(Some(value))
        && is_num(at("startedAt"))
        && is_num(at("at"))
        && at("deadline").is_some_and(|v| v.is_null() || num(v).is_some())
        && at("files")
            .and_then(Value::as_array)
            .is_some_and(|files| files.iter().all(is_overrun_file))
        && match at("laneWaits") {
            None => true,
            Some(w) => matches!(w.as_str(), Some("either" | "it")),
        }
}

fn is_overrun_file(value: &Value) -> bool {
    is_ref(value)
        && value
            .get("usualMs")
            .is_some_and(|v| v.is_null() || num(v).is_some())
}

/// What a standing reads of its daemon (`YieldReads`): its row, its start, and status's lane of a
/// file.
pub struct YieldReads<'a> {
    pub row: &'a YieldRow,
    pub started_at: Option<i64>,
    pub lane_of: &'a dyn Fn(&TestFileRef) -> String,
}

/// `withYieldFacts(pending, lane, run, reads)` of a `running`, `queued` or `unlisted` standing.
pub fn with_yield_facts(
    pending: Object,
    lane: &str,
    run: Option<&RunRecord>,
    reads: &YieldReads<'_>,
) -> Object {
    let row = reads.row;
    let last = last_in(row, lane, run.map(|r| r.id.as_str()), reads.lane_of);
    let ended = run.and_then(|r| row.ended.get(&r.id));
    let mut pending = pending;
    if kind(&pending) == "queued" {
        if let Some(last) = last {
            pending.insert("lastYield", last);
        }
        return pending;
    }
    let Some(run) = run else {
        return pending;
    };
    if kind(&pending) == "unlisted" {
        let mut waited = Object::new();
        waited.insert("lane", lane);
        waited.insert("since", run.started_at);
        waited.insert("files", run.test_files.len() as i64);
        if let Some(ended) = ended {
            waited.insert("ended", ended.clone());
        }
        pending.insert("run", waited);
        return pending;
    }
    let first = reads.started_at.is_some() && first_tier(row, lane, run, reads.lane_of);
    if let Some(tier) = row.tiers.get(&run.id) {
        pending.insert("yields", tier.clone());
    }
    if let Some(ended) = ended {
        pending.insert("ended", ended.clone());
    }
    if let Some(last) = last {
        pending.insert("lastYield", last);
    }
    if first && let Some(started) = reads.started_at {
        pending.insert("yieldsSince", started);
    }
    pending
}

/// `lastIn`: the row's last yield when it cut files of `lane` and a run other than `run_id`, its
/// lane as status words it.
fn last_in(
    row: &YieldRow,
    lane: &str,
    run_id: Option<&str>,
    lane_of: &dyn Fn(&TestFileRef) -> String,
) -> Option<Object> {
    let last = row.last.as_ref()?;
    let cut = last
        .get("files")
        .and_then(Value::as_array)
        .and_then(|files| files.first())
        .and_then(TestFileRef::from_json)?;
    if run_id.is_some_and(|id| last.get("runId").and_then(Value::as_str) == Some(id)) {
        return None;
    }
    if lane_of(&cut) != lane {
        return None;
    }
    let mut last = last.clone();
    last.insert("lane", lane);
    Some(last)
}

/// `firstTier`, rule C: `run`, of several files in a fast lane, is the first tier its daemon
/// started there.
fn first_tier(
    row: &YieldRow,
    lane: &str,
    run: &RunRecord,
    lane_of: &dyn Fn(&TestFileRef) -> String,
) -> bool {
    if run.test_files.len() < 2
        || lane.starts_with(crate::group_lane::SLOW_LANE_PREFIX)
        || row.last.is_some()
    {
        return false;
    }
    !row.lanes.iter().any(|file| lane_of(file) == lane)
}

/// `overrunOf(ref, pending, run, row, now)`: `{ overrun }` when `run` overruns as of `now` and
/// `file` is among its files left and not named ended since.
pub fn overrun_of(
    file: &TestFileRef,
    pending: &Object,
    run: Option<&RunRecord>,
    row: &YieldRow,
    now: i64,
) -> Option<Object> {
    let run = run.filter(|_| kind(pending) == "running")?;
    let tier = row.overruns.get(&run.id)?;
    let at = tier.get("at")?;
    if less(&Value::Int(now), at) {
        return None;
    }
    let id = file.id();
    let ended = row.ended_files.get(&run.id);
    if ended.is_some_and(|files| files.iter().any(|f| f.id() == id)) {
        return None;
    }
    let found = tier
        .get("files")
        .and_then(Value::as_array)?
        .iter()
        .find(|f| TestFileRef::from_json(f).is_some_and(|f| f.id() == id))?;
    let mut overrun = Object::new();
    overrun.insert("path", file.path.as_str());
    overrun.insert("ranMs", age(now, tier.get("startedAt")?));
    overrun.insert(
        "usualMs",
        found.get("usualMs").cloned().unwrap_or(Value::Null),
    );
    overrun.insert("since", at.clone());
    overrun.insert(
        "deadline",
        tier.get("deadline").cloned().unwrap_or(Value::Null),
    );
    if let Some(waits) = tier.get("laneWaits") {
        overrun.insert("laneWaits", waits.clone());
    }
    Some(overrun)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review wave-2b-r2 N2: `readYieldRow` then `withYieldFacts` on Node 26.13.0 (2026-12-11)
    /// gives `{"kind":"running"}` with a lane whose key holds a lone surrogate, and
    /// `yieldsSince: 100` with no lane.
    #[test]
    fn a_lane_counts_whatever_its_key() {
        let run = RunRecord {
            id: "r".to_owned(),
            revision: 1,
            test_files: vec![
                TestFileRef::new("", "a.test.ts"),
                TestFileRef::new("", "b.test.ts"),
            ],
            started_at: 150,
        };
        let lane_of = |_: &TestFileRef| "vitest".to_owned();
        let facts = |lanes: &str| {
            let text = format!(r#"{{"at":200,"tiers":{{}},"lanes":{lanes}}}"#);
            let row = read_yield_row(&squeal_json::parse(&text).unwrap(), 100);
            let reads = YieldReads {
                row: &row,
                started_at: Some(100),
                lane_of: &lane_of,
            };
            let mut running = Object::new();
            running.insert("kind", "running");
            let out = with_yield_facts(running, "vitest", Some(&run), &reads);
            squeal_json::to_string(&Value::Object(out))
        };
        let lone = r#"{"\ud800":{"project":"","path":"a.test.ts"}}"#;
        assert_eq!(facts(lone), r#"{"kind":"running"}"#);
        assert_eq!(facts("{}"), r#"{"kind":"running","yieldsSince":100}"#);
    }
}
