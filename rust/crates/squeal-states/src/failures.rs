//! `knownFailures`: each failing state with the run that recorded it (`withRecorded`,
//! `src/core/retry/recorded.ts`) and the test file's frame of its stack (`withTestFileFrames`,
//! `src/core/delivery/attribution.ts`).

mod scratch;
pub use scratch::{ScratchFailures, Witness};

use std::collections::HashMap;

use squeal_json::{Object, Value};
use squeal_store::repos::worktree;
use squeal_store::{Snapshot, StoreError};

use crate::frame::test_file_frame;
use crate::model::{CheckId, Kind, KnownState, Location, Origin, Outcome, Validity};
use crate::reads::{meta_json, meta_key};
use crate::results::{FingerprintRules, ResultRow, results_by_key, results_for_check};
use crate::retries::{read_retries, retries_at, retry_fact};
use crate::unsaved::unsaved_run;

/// A known failure, with what `withTestFileFrames` and `knownFailureCounts` read of its state.
pub struct KnownFailure {
    pub json: Object,
    pub validity: Validity,
    check: CheckId,
    location: Option<Location>,
}

impl KnownFailure {
    fn of(json: Object, state: &KnownState) -> Self {
        Self {
            json,
            validity: state.validity,
            check: state.check.clone(),
            location: state.location.clone(),
        }
    }
}

/// `withTestFileFrames(store, wt, withRecorded(store, wt, states.notable, revision))`.
pub fn known_failures(
    s: &Snapshot<'_>,
    wt: &str,
    notable: &[KnownState],
    revision: i64,
    rules: &FingerprintRules,
) -> Result<Vec<KnownFailure>, StoreError> {
    let failing: Vec<&KnownState> = notable
        .iter()
        .filter(|s| s.outcome == Outcome::Fail)
        .collect();
    if failing.is_empty() {
        return Ok(Vec::new());
    }
    let producers = meta_map(s, &meta_key("failure-producers:", wt))?;
    let keys: HashMap<String, String> = meta_map(s, &meta_key("failure-keys:", wt))?
        .into_iter()
        .filter_map(|(k, v)| Some((k, v.as_str()?.to_owned())))
        .collect();
    let facts = Facts {
        retries: read_retries(s)?,
        loads: meta_map(s, "failed-run-loads")?,
        remotes: meta_map(s, "failed-run-remotes")?,
    };
    let notes = meta_map(s, "flaky-checks")?;
    let mut out = Vec::new();
    for state in failing {
        let mut failure = known_failure(state, revision);
        if state.check.kind != Kind::Setup {
            // What a run saw of a file that keeps no result has no source to name.
            let file = state.check.test_file();
            // A run that moved its own inputs began at an earlier revision.
            if let Some(run) = unsaved_run(s, wt, &file)?
                && Some(run.revision) <= state.observed_at
            {
                let validity = run.validity(s, wt, &file, state.validity)?;
                failure.insert("unsaved", true);
                failure.insert("validity", validity.as_str());
                let failure = KnownFailure::of(failure, state);
                out.push(KnownFailure {
                    validity,
                    ..failure
                });
                continue;
            }
            let id = state.check.identity();
            let producer = lookup(&producers, &id).filter(|p| is_producer(p));
            let results = results_for_check(s, &state.check)?;
            match producing(wt, state, producer, keys.get(&id), &results, rules) {
                None => failure.insert("recordedUnknown", true),
                Some(row) => {
                    let mut recorded = facts.recorded(s, row, &state.check)?;
                    let note = lookup(&notes, &id).filter(|n| is_note(n));
                    if !note.is_some_and(|n| n["key"] == row.key.as_str()) {
                        recorded.insert("noEarlierPass", true);
                    }
                    failure.insert("recorded", recorded);
                }
            }
        }
        out.push(KnownFailure::of(failure, state));
    }
    with_frames(s, &keys, &mut out)?;
    Ok(out)
}

/// `toKnownFailure`: a failing state as a known failure; `revision` stands in for a missing
/// `observedAt`.
pub fn known_failure(state: &KnownState, revision: i64) -> Object {
    let mut o = Object::new();
    o.insert("check", state.check.json());
    o.insert("outcome", "fail");
    o.insert("validity", state.validity.as_str());
    o.insert("observedAt", state.observed_at.unwrap_or(revision));
    o.insert("summary", state.summary.clone().unwrap_or_default());
    o.insert("fingerprint", state.fingerprint.clone().unwrap_or_default());
    o.insert("location", state.location.as_ref().map(Location::json));
    o
}

/// The global meta rows `RecordedFacts` reads.
struct Facts {
    retries: Vec<Value>,
    loads: Vec<(String, Value)>,
    remotes: Vec<(String, Value)>,
}

impl Facts {
    /// `RecordedFacts` of the producing row, without `noEarlierPass`.
    fn recorded(
        &self,
        s: &Snapshot<'_>,
        row: &ResultRow,
        check: &CheckId,
    ) -> Result<Object, StoreError> {
        let file = check.test_file().id();
        let retry = retry_fact(&retries_at(&self.retries, &file, &row.key));
        // `keptRemote`: the run's files are an object; only a string remote is kept.
        let remote = lookup(&self.remotes, &row.run_id)
            .filter(|files| matches!(files, Value::Object(_)))
            .and_then(|files| files.get(&file))
            .filter(|r| r.as_js_str().is_some());
        let load = lookup(&self.loads, &row.run_id).filter(|l| is_number(Some(l)));
        let root = worktree(s, &row.worktree_id)?.map(|w| w.root);
        Ok(recorded(row, root, load, remote, retry))
    }
}

fn recorded(
    row: &ResultRow,
    root: Option<String>,
    load: Option<&Value>,
    remote: Option<&Value>,
    retry: Option<Value>,
) -> Object {
    let mut facts = Object::new();
    facts.insert("worktreeId", row.worktree_id.as_str());
    facts.insert("worktreeRoot", root);
    facts.insert("revision", row.revision);
    facts.insert("recordedAt", row.recorded_at);
    facts.insert("loadPerCpu", load.cloned().unwrap_or(Value::Null));
    if let Some(remote) = remote {
        facts.insert("remote", remote.clone());
    }
    if let Some(retry) = retry {
        facts.insert("retry", retry);
    }
    facts
}

/// `withTestFileFrames`: a failure whose stored row at its failure key threw at its location
/// gets the frame of its own test file, when the stack names one. Each key's rows read once.
fn with_frames(
    s: &Snapshot<'_>,
    keys: &HashMap<String, String>,
    failures: &mut [KnownFailure],
) -> Result<(), StoreError> {
    let mut rows: HashMap<String, Vec<ResultRow>> = HashMap::new();
    for failure in failures {
        let identity = failure.check.identity();
        let (Some(key), Some(location)) = (keys.get(&identity), &failure.location) else {
            continue;
        };
        if !rows.contains_key(key) {
            rows.insert(key.clone(), results_by_key(s, key)?);
        }
        let row = rows[key]
            .iter()
            .find(|r| r.outcome == Outcome::Fail && r.check.identity() == identity);
        let Some(row) = row else { continue };
        let thrown = row
            .errors
            .first()
            .and_then(|e| e.get("location"))
            .and_then(Location::from_json);
        if thrown.as_ref() != Some(location) {
            continue;
        }
        if let Some(frame) = test_file_frame(&failure.check, &row.errors) {
            failure.json.insert("testFileFrame", frame);
        }
    }
    Ok(())
}

/// `producingResult`: the stored result that recorded the state's failure, named by its
/// producer and failure key; `None` when either is unknown or no result matches.
fn producing<'r>(
    wt: &str,
    state: &KnownState,
    producer: Option<&Value>,
    failure_key: Option<&String>,
    results: &'r [ResultRow],
    rules: &FingerprintRules,
) -> Option<&'r ResultRow> {
    let producer = producer?;
    let key = failure_key?;
    let run_id = producer["runId"].as_str()?;
    let recorded_at = as_f64(&producer["recordedAt"])?;
    results.iter().find(|r| {
        r.run_id == run_id
            && r.recorded_at as f64 == recorded_at
            && r.key == *key
            && matches_state(wt, state, r, rules)
    })
}

// Both readers bind the key, run and epoch first. The status reader compares
// JS numbers above; scratch can compare exact integer milliseconds.
fn matches_state(wt: &str, state: &KnownState, r: &ResultRow, rules: &FingerprintRules) -> bool {
    let from = match &state.origin {
        Some(Origin::Own) => r.worktree_id == wt && Some(r.revision) == state.observed_at,
        Some(Origin::Inherited { worktree_id, .. }) => r.worktree_id == *worktree_id,
        Some(Origin::Imported { import_id, .. }) => {
            r.worktree_id.strip_prefix("import:") == Some(import_id.as_str())
        }
        None => false,
    };
    from && r.outcome == state.outcome
        && r.commit == state.commit
        && rules.same(rules.of(r).as_ref(), state.fingerprint.as_deref())
}

/// A meta row's object as entries in stored order; empty when it is no object.
fn meta_map(s: &Snapshot<'_>, key: &str) -> Result<Vec<(String, Value)>, StoreError> {
    let Some(Value::Object(map)) = meta_json(s, key)? else {
        return Ok(Vec::new());
    };
    Ok(map
        .iter()
        .filter_map(|(k, v)| Some((k.as_str()?.to_owned(), v.clone())))
        .collect())
}

fn lookup<'m>(map: &'m [(String, Value)], key: &str) -> Option<&'m Value> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn is_number(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Int(_) | Value::Real(_)))
}

fn as_f64(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// `isProducer`: `{ runId: string, recordedAt: number }`.
fn is_producer(value: &Value) -> bool {
    value.get("runId").and_then(Value::as_js_str).is_some() && is_number(value.get("recordedAt"))
}

/// `isNote` of `readFlakyNotes`.
fn is_note(value: &Value) -> bool {
    let outcome = |key: &str| value.get(key).is_some_and(|v| *v == "pass" || *v == "fail");
    let text = |key: &str| value.get(key).and_then(Value::as_js_str).is_some();
    text("key")
        && outcome("from")
        && outcome("to")
        && text("fromWorktreeId")
        && text("toWorktreeId")
        && is_number(value.get("at"))
        && value.get("failure").is_none_or(|f| f.as_js_str().is_some())
}
