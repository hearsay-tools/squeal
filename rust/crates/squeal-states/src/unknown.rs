//! Why an `unknown` file has no result (`unknownReasons`, `checksByFile`, `keyedUnlisted`,
//! `src/core/status/unknown-files.ts`; the recorded entries of `readUnknownFiles`,
//! `src/core/scheduler/unknown-files.ts`).

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use squeal_json::{JsString, Value};
use squeal_store::{Snapshot, StoreError, stored_not_run};

use crate::claims::claimant_of;
use crate::header::js_revision;
use crate::js::{is_num, is_text};
use crate::model::{KeyRow, Kind, KnownState, Outcome, TestFileRef, Validity};
use crate::reads::{meta_json, meta_key};
use crate::remote::dormant_not_run;

/// `UnknownTestFile` as a standing reads it: whether it ran, why, the recorded cause and the
/// not-run reason.
#[derive(Debug, Clone, PartialEq)]
pub struct UnknownFile {
    pub ran: bool,
    /// `null` only when an unknown check kept no reason and no record names one.
    pub reason: Option<JsString>,
    pub cause: Option<String>,
    pub not_run: Option<Value>,
}

/// `checksByFile(states)`: each test file's states, by `testFileId`.
pub fn checks_by_file(states: &[KnownState]) -> HashMap<String, Vec<&KnownState>> {
    let mut by_file: HashMap<String, Vec<&KnownState>> = HashMap::new();
    for state in states {
        by_file
            .entry(state.check.test_file().id())
            .or_default()
            .push(state);
    }
    by_file
}

/// `keyedUnlisted(row, refined, count)`: keyed after the last listed revision, with no result.
pub fn keyed_unlisted(row: &KeyRow, refined: Option<f64>, count: i64) -> bool {
    count == 0
        && row.key.is_some()
        && row.pending.is_none()
        && refined.is_some_and(|refined| js_revision(row.revision) > refined)
}

/// The recorded causes this reader knows (`CAUSES`).
const CAUSES: [&str; 4] = ["timeout", "install", "runner", "setup"];

/// `unknownReasons(store, worktreeId, states, root, now)`, for one worktree's read.
pub struct UnknownReasons<'s, 'c> {
    s: &'s Snapshot<'c>,
    wt: String,
    now: i64,
    /// `readUnknownFiles`, by `testFileId`.
    recorded: HashMap<String, Value>,
    unknown_runs: OnceCell<HashMap<String, Value>>,
    /// Projects whose global setup failed.
    setups: HashSet<String>,
    /// `readRefined` (a JavaScript number) and the latest revision, as the header read them.
    refined: Option<f64>,
    latest: i64,
    dormant: OnceCell<Option<String>>,
    lookup_only: bool,
    queue_known: bool,
}

impl<'s, 'c> UnknownReasons<'s, 'c> {
    pub fn new(
        s: &'s Snapshot<'c>,
        wt: &str,
        notable: &[KnownState],
        (refined, latest): (Option<f64>, i64),
        (lookup_only, queue_known): (bool, bool),
        now: i64,
    ) -> Result<Self, StoreError> {
        let setups = notable
            .iter()
            .filter(|st| st.check.kind == Kind::Setup && st.outcome == Outcome::Fail)
            .map(|st| st.check.project.clone())
            .collect();
        Ok(Self {
            s,
            wt: wt.to_owned(),
            now,
            recorded: read_unknown_files(s, wt)?,
            unknown_runs: OnceCell::new(),
            setups,
            refined,
            latest,
            dormant: OnceCell::new(),
            lookup_only,
            queue_known,
        })
    }

    /// `ofCounted(row, count, notable)`.
    pub fn of_counted(
        &self,
        row: &KeyRow,
        count: i64,
        own: &[&KnownState],
    ) -> Result<UnknownFile, StoreError> {
        if let Some(reason) = self.recorded(row) {
            return Ok(reason);
        }
        self.reason(row, count, own)
    }

    /// A reason recorded for this exact key, including an observed run
    /// whose states are stale because its module moved (032-1196).
    pub(crate) fn recorded(&self, row: &KeyRow) -> Option<UnknownFile> {
        let entry = self.recorded.get(&row.test_file.id());
        // `entry.key === row.key`: a key is a string or `null`.
        let same_key = |e: &&Value| match (&e["key"], row.key.as_deref()) {
            (Value::Null, None) => true,
            (key, Some(row_key)) => *key == row_key,
            _ => false,
        };
        if let Some(entry) = entry.filter(same_key) {
            // `isEntry` holds the reason as a JavaScript string.
            let reason = entry["reason"].as_js_str().cloned().unwrap_or_default();
            return Some(UnknownFile {
                ran: entry["ran"] == Value::Bool(true),
                not_run: stored_not_run(entry.get("notRun"), &reason),
                cause: entry["cause"]
                    .as_str()
                    .filter(|c| CAUSES.contains(c))
                    .map(str::to_owned),
                reason: Some(reason),
            });
        }
        None
    }

    fn file(reason: Option<&str>, cause: Option<&str>, not_run: Option<Value>) -> UnknownFile {
        UnknownFile {
            ran: false,
            reason: reason.map(JsString::from),
            cause: cause.map(str::to_owned),
            not_run,
        }
    }

    fn reason(
        &self,
        row: &KeyRow,
        count: i64,
        own: &[&KnownState],
    ) -> Result<UnknownFile, StoreError> {
        let summary = own
            .iter()
            .find(|st| st.validity == Validity::Unknown)
            .and_then(|st| st.summary.clone());
        if let Some(summary) = summary {
            let summary = JsString::from(summary.as_str());
            let runs = self.unknown_runs()?;
            let run = runs.get(&row.test_file.id());
            // The file's unknown-run record, when it is this summary's (`run.reason === summary`).
            let stored = run
                .filter(|r| r["reason"].as_js_str() == Some(&summary))
                .and_then(|r| r.get("notRun"));
            let not_run = stored_not_run(stored, &summary);
            return Ok(UnknownFile {
                ran: false,
                reason: Some(summary),
                cause: None,
                not_run,
            });
        }
        let Some(key) = row.key.as_deref() else {
            let text = "no key: its project's environment or closure is not known (a runner call failed), or a closure path is untracked";
            return Ok(Self::file(Some(text), Some("runner"), None));
        };
        if self.setups.contains(&row.test_file.project) {
            let text = "its project's global setup failed";
            return Ok(Self::file(Some(text), Some("setup"), None));
        }
        if let Some(root) = claimant_of(self.s, &self.wt, &row.test_file, key, self.now)? {
            let text = format!("{root}'s daemon is running its key");
            return Ok(Self::file(Some(&text), None, None));
        }
        if count > 0 {
            return Ok(Self::file(None, None, None));
        }
        // `pendingListing()`: the latest revision is past the last listed one.
        let pending_listing = self.refined.is_some_and(|r| js_revision(self.latest) > r);
        if pending_listing && keyed_unlisted(row, self.refined, count) {
            let queues = if row.revision == self.latest {
                "its listing".to_owned()
            } else {
                format!("the listing of revision {}", self.latest)
            };
            let text = format!(
                "revision {}, which keys it, is not listed yet; {queues} queues it",
                row.revision
            );
            return Ok(Self::file(Some(&text), None, None));
        }
        if let Some(asleep) = self.dormant()? {
            return Ok(Self::file(Some(&asleep), Some("never-run"), None));
        }
        let text = if !self.queue_known {
            "never run at this key; a run may already be queued"
        } else if self.lookup_only {
            "never run at this key: the baseline is lookup-only, so nothing queued it"
        } else {
            "never run at this key, and nothing queued it"
        };
        Ok(Self::file(Some(text), Some("never-run"), None))
    }

    /// `store.failures.unknownRuns(worktreeId)` by `testFileId`, the newest last, read once.
    fn unknown_runs(&self) -> Result<&HashMap<String, Value>, StoreError> {
        if let Some(runs) = self.unknown_runs.get() {
            return Ok(runs);
        }
        let mut by_file = HashMap::new();
        if let Some(Value::Array(list)) = meta_json(self.s, "unknown-runs")? {
            for run in list.into_iter().filter(is_unknown_run) {
                if run["worktreeId"] != self.wt.as_str() {
                    continue;
                }
                if let Some(file) = TestFileRef::from_json(&run["testFile"]) {
                    by_file.insert(file.id(), run);
                }
            }
        }
        Ok(self.unknown_runs.get_or_init(|| by_file))
    }

    /// `dormantNotRun(readRemoteFacts(store, worktreeId))`, read once.
    fn dormant(&self) -> Result<Option<String>, StoreError> {
        if let Some(dormant) = self.dormant.get() {
            return Ok(dormant.clone());
        }
        let line = self.s.meta(&meta_key("remote-summary:", &self.wt))?;
        let dormant = line
            .filter(|l| !l.is_empty())
            .and_then(|l| dormant_not_run(&l));
        Ok(self.dormant.get_or_init(|| dormant).clone())
    }
}

/// `readUnknownFiles(store, worktreeId)`: the well-formed entries by `testFileId`, the last kept.
fn read_unknown_files(s: &Snapshot<'_>, wt: &str) -> Result<HashMap<String, Value>, StoreError> {
    let mut entries = HashMap::new();
    if let Some(Value::Array(list)) = meta_json(s, &meta_key("unknown-files:", wt))? {
        for entry in list.into_iter().filter(is_unknown_file) {
            if let Some(file) = TestFileRef::from_json(&entry["testFile"]) {
                entries.insert(file.id(), entry);
            }
        }
    }
    Ok(entries)
}

fn is_plain_object(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Object(_)))
}

/// `isEntry` of `scheduler/unknown-files.ts`.
fn is_unknown_file(v: &Value) -> bool {
    let file = v.get("testFile");
    is_plain_object(Some(v))
        && is_plain_object(file)
        && is_text(file.and_then(|f| f.get("path")))
        && is_text(file.and_then(|f| f.get("project")))
        && v.get("key")
            .is_some_and(|k| k.is_null() || k.as_js_str().is_some())
        && is_text(v.get("reason"))
        && v.get("ran").and_then(Value::as_bool).is_some()
        && v.get("samples")
            .and_then(Value::as_array)
            .is_some_and(|s| s.iter().all(|p| p.as_js_str().is_some()))
        && is_num(v.get("revision"))
        && is_num(v.get("at"))
}

/// `isEntry` of `store/repos/unknown-runs.ts`.
fn is_unknown_run(v: &Value) -> bool {
    let file = v.get("testFile");
    is_plain_object(Some(v))
        && is_plain_object(file)
        && is_text(v.get("worktreeId"))
        && is_text(file.and_then(|f| f.get("project")))
        && is_text(file.and_then(|f| f.get("path")))
        && v.get("runId")
            .is_some_and(|r| r.is_null() || r.as_js_str().is_some())
        && is_num(v.get("revision"))
        && is_text(v.get("reason"))
        && is_num(v.get("at"))
}
