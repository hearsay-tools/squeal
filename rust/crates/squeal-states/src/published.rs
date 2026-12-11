//! What the live daemon published for status beside its runs: its named waits' batches
//! (`publishedBatches`, `src/core/scheduler/promotions-row.ts`), its lanes' waits for quiet
//! (`publishedWaits`, `quiet.ts`) and for the pool (`publishedPoolWaits`, `pool-wait.ts`).

use std::collections::HashMap;

use squeal_json::{JsString, Object, Value};
use squeal_store::{Snapshot, StoreError};

use crate::js::{entries_of, is_num, is_object, less, num};
use crate::reads::{meta_json, meta_key};

/// `SLOT_WAITER_FRESH_MS`: a pool-wait row older than this says nothing.
const SLOT_WAITER_FRESH_MS: i64 = 30_000;

/// `RUN_WAIT_PREFIX`: a returning run's wait for the pool, by `runWaitKey`.
const RUN_WAIT_PREFIX: &str = "run:";

/// `runWaitKey(runId)`.
pub fn run_wait_key(run_id: &str) -> String {
    format!("{RUN_WAIT_PREFIX}{run_id}")
}

/// `publishedBatches`: each `testFileId` a promotion holds at `now`, with its batch's place
/// (`BatchPlace`), `None` for an entry of a daemon before batches.
pub fn published_batches(
    s: &Snapshot<'_>,
    wt: &str,
    started: i64,
    now: i64,
) -> Result<HashMap<String, Option<Value>>, StoreError> {
    let mut places = HashMap::new();
    let Some((at, entries)) = read_row(s, wt)? else {
        return Ok(places);
    };
    if at < started as f64 {
        return Ok(places);
    }
    let batches: Vec<usize> = (0..entries.len())
        .filter(|&i| is_batch(&entries[i]))
        .collect();
    for (i, p) in entries.iter().enumerate() {
        // `batches.indexOf(p) + 1`.
        let position = batches.iter().position(|&b| b == i).map_or(0, |at| at + 1);
        let until = num(&p["until"]).unwrap_or(f64::NAN);
        if position == 0 && (p.get("batch").is_some() || until <= now as f64) {
            continue;
        }
        let files = strings(if position == 0 {
            p.get("files")
        } else {
            p.get("batch").and_then(|b| b.get("files"))
        });
        let place = (position != 0).then(|| {
            let end = p.get("batch").and_then(|b| b.get("estimatedEnd"));
            let mut o = Object::new();
            o.insert("position", position as i64);
            o.insert("of", batches.len() as i64);
            o.insert("files", files.len() as i64);
            o.insert(
                "estimatedEnd",
                end.filter(|e| num(e).is_some())
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            Value::Object(o)
        });
        // A path with a lone surrogate counts in its batch but is never a file's path.
        for f in files.iter().filter_map(JsString::as_str) {
            places.entry(f.to_owned()).or_insert_with(|| place.clone());
        }
    }
    Ok(places)
}

/// `readRow`: the row's `at` and its well-formed entries; `None` with none or one that does not
/// parse.
fn read_row(s: &Snapshot<'_>, wt: &str) -> Result<Option<(f64, Vec<Value>)>, StoreError> {
    let Some(row) = meta_json(s, &meta_key("promotions:", wt))? else {
        return Ok(None);
    };
    let (Some(at), Some(promotions)) = (
        row.get("at").and_then(num),
        row.get("promotions").and_then(Value::as_array),
    ) else {
        return Ok(None);
    };
    let entries = promotions
        .iter()
        .filter(|p| {
            is_object(Some(p))
                && is_num(p.get("until"))
                && p.get("files").and_then(Value::as_array).is_some()
        })
        .cloned()
        .collect();
    Ok(Some((at, entries)))
}

/// `isBatch`: `typeof p.batch === "object" && p.batch !== null && (p.batch.files?.length ?? 0) > 0`.
fn is_batch(p: &Value) -> bool {
    let Some(batch) = p.get("batch").filter(|b| is_object(Some(b))) else {
        return false;
    };
    let length = match batch.get("files") {
        Some(Value::Array(items)) => items.len() as f64,
        Some(Value::String(text)) => text.len_utf16() as f64,
        Some(Value::Object(o)) => o.get("length").and_then(num).unwrap_or(0.0),
        _ => 0.0,
    };
    length > 0.0
}

/// `strings(value)`: the strings of an array; none for anything else.
fn strings(value: Option<&Value>) -> Vec<JsString> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|f| f.as_js_str().cloned())
                .collect()
        })
        .unwrap_or_default()
}

/// `PublishedQuiet`: each lane's end of its wait for quiet after a cancel (`backlog`) and before
/// its catch-up (`catchUp`).
#[derive(Debug, Default)]
pub struct Quiet {
    pub backlog: HashMap<String, Value>,
    pub catch_up: HashMap<String, Value>,
}

/// `publishedWaits(store, worktreeId, daemonStartedAt, now)`.
pub fn published_waits(
    s: &Snapshot<'_>,
    wt: &str,
    started: i64,
    now: i64,
) -> Result<Quiet, StoreError> {
    let Some(row) = meta_json(s, &meta_key("quiet:", wt))? else {
        return Ok(Quiet::default());
    };
    let Some(at) = row.get("at").filter(|at| num(at).is_some()) else {
        return Ok(Quiet::default());
    };
    if less(at, &Value::Int(started)) {
        return Ok(Quiet::default());
    }
    Ok(Quiet {
        backlog: ends_after(row.get("lanes"), now),
        catch_up: ends_after(row.get("catchUp"), now),
    })
}

fn ends_after(lanes: Option<&Value>, now: i64) -> HashMap<String, Value> {
    entries_of(lanes)
        .into_iter()
        .filter(|(_, end)| num(end).is_some_and(|end| end > now as f64))
        .map(|(lane, end)| (lane, end.clone()))
        .collect()
}

/// `publishedPoolWaits(store, worktreeId, daemonStartedAt, now)`: each lane's (and returning
/// run's) wait for the pool, as stored.
pub fn published_pool_waits(
    s: &Snapshot<'_>,
    wt: &str,
    started: i64,
    now: i64,
) -> Result<HashMap<String, Value>, StoreError> {
    let Some(row) = meta_json(s, &meta_key("pool-wait:", wt))? else {
        return Ok(HashMap::new());
    };
    let Some(at) = row.get("at").and_then(num) else {
        return Ok(HashMap::new());
    };
    if at < started as f64 || now as f64 - at > SLOT_WAITER_FRESH_MS as f64 {
        return Ok(HashMap::new());
    }
    if !is_object(row.get("lanes")) {
        return Ok(HashMap::new());
    }
    Ok(entries_of(row.get("lanes"))
        .into_iter()
        .filter(|(_, w)| is_pool_wait(w))
        .map(|(lane, w)| (lane, w.clone()))
        .collect())
}

fn is_pool_wait(w: &Value) -> bool {
    is_object(Some(w))
        && is_num(w.get("since"))
        && w.get("busyCores")
            .is_some_and(|b| b.is_null() || num(b).is_some())
        && is_num(w.get("cpus"))
        && is_num(w.get("hostSlots"))
        && is_num(w.get("grants"))
}

/// `quietWait(quiet, lane)`: the wait that holds `lane`'s queued files longest, after a cancel or
/// before its catch-up.
pub fn quiet_wait(quiet: Option<&Quiet>, lane: &str) -> Option<Object> {
    let quiet = quiet?;
    let backlog = quiet.backlog.get(lane);
    let catch_up = quiet.catch_up.get(lane);
    let mut o = Object::new();
    if let Some(catch_up) = catch_up
        && backlog.is_none_or(|backlog| less(backlog, catch_up))
    {
        o.insert("quietUntil", catch_up.clone());
        o.insert("quietCatchUp", true);
        return Some(o);
    }
    o.insert("quietUntil", backlog?.clone());
    Some(o)
}
