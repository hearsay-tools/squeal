//! `unknownTestFiles` (`unknownTestFilesOf` and `unknownReasons` in
//! `src/core/status/unknown-files.ts`): the test files with no result at their current key and
//! none on the way, each with why.

use std::collections::{HashMap, HashSet};

use squeal_code::Collation;
use squeal_json::{Object, Value};
use squeal_store::repos::latest_revision;
use squeal_store::{Snapshot, StoreError, failed_runners::FailedRunners, stored_not_run};

use crate::inputs::{FileTally, NotableState, StatesView};
use crate::js_number::string_to_number;
use crate::keys::{TestFileKey, test_file_id};
use crate::notes::number;
use crate::remote::{dormant_not_run, remote_summary};

/// The most files a snapshot lists (`UNKNOWN_FILES_LISTED`); `total` counts the rest.
pub const UNKNOWN_FILES_LISTED: usize = 20;

/// The other worktree whose live daemon runs a file's key now (`claimantOf` in
/// `src/core/status/open-runs.ts`, row 032-13): its root, or `None`.
pub type Claimant<'a> = dyn FnMut(&TestFileKey) -> Result<Option<String>, StoreError> + 'a;

/// What `unknownTestFilesOf` reads beyond the store: the states (row 032-13), whether the
/// baseline is lookup-only (`readPolicy(root).baseline.onStart`, row 032-11), the claimant, and
/// the collation `localeCompare` sorts by.
pub struct UnknownReads<'a> {
    pub states: &'a StatesView,
    pub keys: &'a [TestFileKey],
    pub lookup_only: bool,
    /// Whether a file with no pending phase is surely not queued.
    pub queue_known: bool,
    pub claimant: &'a mut Claimant<'a>,
    pub collation: &'a Collation,
}

/// `unknownTestFilesOf`: `{ unknownTestFiles: { total, files } }`, or nothing when none is unknown.
pub fn unknown_test_files(
    s: &Snapshot<'_>,
    worktree_id: &str,
    reads: UnknownReads<'_>,
) -> Result<Object, StoreError> {
    let tally = |row: &TestFileKey| {
        reads
            .states
            .files
            .get(&row.id())
            .copied()
            .unwrap_or_default()
    };
    let mut unknown: Vec<&TestFileKey> = reads
        .keys
        .iter()
        .filter(|row| {
            let own = tally(row);
            if (row.key.is_some() && row.pending.is_some()) || own.pending > 0 {
                return false;
            }
            row.key.is_none() || own.count == 0 || own.unknown > 0
        })
        .collect();
    let mut out = Object::new();
    if unknown.is_empty() {
        return Ok(out);
    }
    let total = unknown.len();
    unknown.sort_by(|a, b| reads.collation.compare(&a.id(), &b.id()));
    let mut notable: HashMap<String, Vec<&NotableState>> = HashMap::new();
    for state in &reads.states.notable {
        notable
            .entry(test_file_id(&state.project, &state.test_path))
            .or_default()
            .push(state);
    }
    let mut reasons = Reasons::new(s, worktree_id, reads.states, &reads)?;
    let mut files = Vec::new();
    for row in unknown.into_iter().take(UNKNOWN_FILES_LISTED) {
        let own = notable.get(&row.id()).map_or(&[][..], Vec::as_slice);
        files.push(reasons.of_counted(row, tally(row), own, reads.claimant)?);
    }
    let mut listed = Object::new();
    listed.insert("total", i64::try_from(total).unwrap_or(i64::MAX));
    listed.insert("files", Value::Array(files));
    if !reads.queue_known {
        listed.insert("queueUnknown", true);
    }
    out.insert("unknownTestFiles", listed);
    Ok(out)
}

/// `unknownReasons`: what the store keeps on why a file has no result.
struct Reasons<'s, 'c> {
    s: &'s Snapshot<'c>,
    worktree_id: String,
    recorded: HashMap<String, Value>,
    unknown_runs: Option<HashMap<String, Value>>,
    setups: HashSet<String>,
    refined: Option<f64>,
    latest: f64,
    lookup_only: bool,
    queue_known: bool,
    failed: FailedRunners,
}

impl<'s, 'c> Reasons<'s, 'c> {
    fn new(
        s: &'s Snapshot<'c>,
        worktree_id: &str,
        states: &StatesView,
        reads: &UnknownReads<'_>,
    ) -> Result<Self, StoreError> {
        let refined = s
            .meta(&format!("refined.{worktree_id}"))?
            .map(|raw| string_to_number(&raw))
            .filter(|n| n.is_finite() && n.fract() == 0.0);
        let latest = latest_revision(s, worktree_id)?.map_or(0, |r| r.number);
        let setups = states
            .notable
            .iter()
            .filter(|st| st.kind == "setup" && st.outcome == "fail")
            .map(|st| st.project.clone())
            .collect();
        #[allow(clippy::cast_precision_loss)]
        let latest = latest as f64;
        Ok(Self {
            s,
            worktree_id: worktree_id.to_owned(),
            recorded: recorded_unknown_files(s, worktree_id)?,
            unknown_runs: None,
            setups,
            refined,
            latest,
            lookup_only: reads.lookup_only,
            queue_known: reads.queue_known,
            failed: FailedRunners::read(s, worktree_id)?,
        })
    }

    /// `ofCounted`: the file's record at its key, else why from the store.
    fn of_counted(
        &mut self,
        row: &TestFileKey,
        tally: FileTally,
        own: &[&NotableState],
        claimant: &mut Claimant<'_>,
    ) -> Result<Value, StoreError> {
        let mut out = Object::new();
        out.insert("testFile", row.test_file.json());
        // 003-52: no earlier record explains a file whose runner cannot list now.
        if row.key.is_none()
            && let Some(why) = self.failed.why(&row.test_file.project)
        {
            out.insert("ran", false);
            out.insert("samples", Value::Array(Vec::new()));
            out.insert("reason", why);
            out.insert("cause", "runner");
            return Ok(Value::Object(out));
        }
        if let Some(entry) = self.recorded.get(&row.id()) {
            // `entry.key === row.key`: `null` or a string (`isEntry`); a string with a lone
            // surrogate equals no stored key.
            let same = match entry.get("key") {
                Some(Value::Null) => row.key.is_none(),
                Some(Value::String(key)) => row.key.as_deref().is_some_and(|k| key == k),
                _ => false,
            };
            if same {
                for member in ["ran", "reason", "samples", "cause", "notRun"] {
                    match entry.get(member) {
                        Some(Value::Null) | None if member == "notRun" || member == "cause" => {}
                        Some(value) => out.insert(member, value.clone()),
                        None => {}
                    }
                }
                return Ok(Value::Object(out));
            }
        }
        out.insert("ran", false);
        out.insert("samples", Value::Array(Vec::new()));
        self.reason(row, tally.count, own, claimant, &mut out)?;
        Ok(Value::Object(out))
    }

    /// `reason`: `reason`, then `cause` or `notRun` where one applies.
    fn reason(
        &mut self,
        row: &TestFileKey,
        count: i64,
        own: &[&NotableState],
        claimant: &mut Claimant<'_>,
        out: &mut Object,
    ) -> Result<(), StoreError> {
        if let Some(summary) = own
            .iter()
            .find(|st| st.validity == "unknown")
            .and_then(|st| st.summary.as_ref())
        {
            let runs = self.unknown_runs()?;
            let run = runs
                .get(&row.id())
                .filter(|run| run.get("reason").and_then(Value::as_js_str) == Some(summary));
            // The run's `notRun` member, absent when it has none (`undefined`).
            let stored = run.and_then(|run| run.get("notRun"));
            out.insert("reason", summary);
            if let Some(not_run) = stored_not_run(stored, summary) {
                out.insert("notRun", not_run);
            }
            return Ok(());
        }
        if row.key.is_none() {
            out.insert(
                "reason",
                "no key: its project's environment or closure is not known (a runner call failed), or a closure path is untracked",
            );
            out.insert("cause", "runner");
            return Ok(());
        }
        if self.setups.contains(&row.test_file.project) {
            out.insert("reason", "its project's global setup failed");
            out.insert("cause", "setup");
            return Ok(());
        }
        if let Some(root) = claimant(row)? {
            out.insert("reason", format!("{root}'s daemon is running its key"));
            return Ok(());
        }
        if count > 0 {
            out.insert("reason", Value::Null);
            return Ok(());
        }
        let pending_listing = self.refined.is_some_and(|refined| self.latest > refined);
        #[allow(clippy::cast_precision_loss)]
        let keyed_unlisted = row.pending.is_none()
            && self
                .refined
                .is_some_and(|refined| row.revision as f64 > refined);
        if pending_listing && keyed_unlisted {
            #[allow(clippy::cast_precision_loss)]
            let queues = if row.revision as f64 == self.latest {
                "its listing".to_owned()
            } else {
                format!(
                    "the listing of revision {}",
                    squeal_json::number(self.latest)
                )
            };
            out.insert(
                "reason",
                format!(
                    "revision {}, which keys it, is not listed yet; {queues} queues it",
                    row.revision
                ),
            );
            return Ok(());
        }
        let summary = remote_summary(self.s, &self.worktree_id)?;
        if let Some(asleep) = dormant_not_run(summary.as_deref()) {
            out.insert("reason", asleep);
            out.insert("cause", "never-run");
            return Ok(());
        }
        out.insert(
            "reason",
            if !self.queue_known {
                "never run at this key; a run may already be queued"
            } else if self.lookup_only {
                "never run at this key: the baseline is lookup-only, so nothing queued it"
            } else {
                "never run at this key, and nothing queued it"
            },
        );
        out.insert("cause", "never-run");
        Ok(())
    }

    /// The worktree's unknown-run records by `testFileId`, the newest of each, read once.
    fn unknown_runs(&mut self) -> Result<&HashMap<String, Value>, StoreError> {
        if self.unknown_runs.is_none() {
            let mut by_file = HashMap::new();
            for run in meta_list(self.s, "unknown-runs")? {
                if !is_unknown_run(&run)
                    || run.get("worktreeId").and_then(Value::as_str) != Some(&self.worktree_id)
                {
                    continue;
                }
                by_file.insert(file_id_of(&run), run);
            }
            self.unknown_runs = Some(by_file);
        }
        Ok(self.unknown_runs.as_ref().expect("read above"))
    }
}

/// A `meta` value holding a JSON array (`readMetaList`); empty when absent or unreadable.
fn meta_list(s: &Snapshot<'_>, key: &str) -> Result<Vec<Value>, StoreError> {
    Ok(match s.meta(key)?.map(|raw| squeal_json::parse(&raw)) {
        Some(Ok(Value::Array(items))) => items,
        _ => Vec::new(),
    })
}

/// `testFileId(entry.testFile)` of an entry `is_test_file` accepted with well-formed strings;
/// one with a lone surrogate keys no listed file, so it is left out before (`is_test_file`).
fn file_id_of(entry: &Value) -> String {
    let member = |key: &str| {
        entry
            .get("testFile")
            .and_then(|f| f.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    test_file_id(&member("project"), &member("path"))
}

/// `isTestFile`, narrowed to well-formed strings: an entry whose project or path holds a lone
/// surrogate is a test file in TypeScript, but is read only by the id of a listed file (SQLite
/// TEXT, well-formed), which its id never equals. Leaving it out changes no lookup.
fn is_test_file(entry: &Value) -> bool {
    let Some(file) = entry.get("testFile").and_then(Value::as_object) else {
        return false;
    };
    entry.as_object().is_some()
        && file.get("project").and_then(Value::as_str).is_some()
        && file.get("path").and_then(Value::as_str).is_some()
}

/// `isEntry` of `src/core/store/repos/unknown-runs.ts`.
fn is_unknown_run(v: &Value) -> bool {
    is_test_file(v)
        && v.get("worktreeId").and_then(Value::as_js_str).is_some()
        && matches!(v.get("runId"), Some(Value::Null | Value::String(_)))
        && v.get("revision").and_then(number).is_some()
        && v.get("reason").and_then(Value::as_js_str).is_some()
        && v.get("at").and_then(number).is_some()
}

/// `isEntry` of `src/core/scheduler/unknown-files.ts`.
fn is_unknown_file(v: &Value) -> bool {
    is_test_file(v)
        && matches!(v.get("key"), Some(Value::Null | Value::String(_)))
        && v.get("reason").and_then(Value::as_js_str).is_some()
        && v.get("ran").and_then(Value::as_bool).is_some()
        && v.get("samples")
            .and_then(Value::as_array)
            .is_some_and(|s| s.iter().all(|p| p.as_js_str().is_some()))
        && v.get("revision").and_then(number).is_some()
        && v.get("at").and_then(number).is_some()
}

/// The causes a record may keep (`CAUSES`); another is dropped (`knownFields`).
const CAUSES: [&str; 4] = ["timeout", "install", "runner", "setup"];

/// `readUnknownFiles`: the recorded unknown files by `testFileId`, the last of each, with an
/// unknown cause dropped and `notRun` as `storedNotRun` reads it.
fn recorded_unknown_files(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<HashMap<String, Value>, StoreError> {
    let mut out = HashMap::new();
    for entry in meta_list(s, &format!("unknown-files:{worktree_id}"))? {
        if !is_unknown_file(&entry) {
            continue;
        }
        let mut known = Object::new();
        let reason = entry
            .get("reason")
            .and_then(Value::as_js_str)
            .cloned()
            .unwrap_or_default();
        for (key, value) in entry.as_object().expect("an object").iter() {
            let cause_unknown = key.as_str() == Some("cause")
                && !value.as_str().is_some_and(|c| CAUSES.contains(&c));
            if key.as_str() == Some("notRun") || cause_unknown {
                continue;
            }
            known.insert(key.clone(), value.clone());
        }
        let stored = entry.get("notRun");
        if let Some(not_run) = stored_not_run(stored, &reason) {
            known.insert("notRun", not_run);
        }
        out.insert(file_id_of(&entry), Value::Object(known));
    }
    Ok(out)
}
