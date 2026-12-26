use super::super::{real, resolve, text};
use super::{
    BatchFile,
    errors::{error, location},
    events::{Failures, Owners, final_attempt},
    observed::{Graph, Observed},
    parse_events, reporters,
};
use crate::process::command::CommandFailure;
use squeal_json::{JsString, Value};
use squeal_keys::{
    failure::{Described, SourceLocation, describe_runner_failure},
    volatile::TempRoots,
};
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail,
    Skip,
}
#[derive(Debug)]
pub struct CheckResult {
    pub full_name: JsString,
    pub outcome: Outcome,
    pub duration_ms: f64,
    pub location: Option<SourceLocation>,
    pub errors: Vec<Value>,
    pub failure: Option<Described>,
}
#[derive(Debug)]
pub struct Focused {
    pub collected: Option<i64>,
    pub matched: usize,
}
#[derive(Debug)]
pub struct FileReport {
    pub path: String,
    /// No items before filtering, including a module skip, in a finished collection.
    pub empty_collection: bool,
    pub results: Vec<CheckResult>,
    pub file_error: Option<CommandFailure>,
    pub skipped: Option<JsString>,
    pub duration_ms: u64,
    pub observed: Option<Observed>,
    pub focused: Option<Focused>,
}
impl FileReport {
    /// A reported observation can outlive a filter or a cut. It does not
    /// by itself prove the file finished.
    pub fn is_complete(&self) -> bool {
        self.empty_collection
            || !self.results.is_empty()
            || self.file_error.is_some()
            || self.skipped.is_some()
            || self.focused.is_some()
    }
}
#[derive(Debug, Default)]
pub struct BatchReport {
    pub completed: Vec<FileReport>,
    /// Conflicting file identities or a failure without a unique reported owner.
    pub unmatched_failure: bool,
    /// A reason to show even when a failed collector has no unique owner.
    pub collection_failure: Option<JsString>,
    pub session_finished: bool,
    /// Only a whole container run can certify results from multiple processes.
    pub multiple_reporters: bool,
    pub session: Vec<String>,
    pub refused: Vec<String>,
    pub address_ids: Vec<JsString>,
}

struct Context<'a> {
    root: &'a Path,
    rootdir: &'a Path,
    base: &'a Path,
    roots: TempRoots,
}
impl Context<'_> {
    fn join(
        &self,
        item: &Value,
        file: &str,
        phases: &[&Value],
        mirrored: bool,
    ) -> Option<CheckResult> {
        let id = item["nodeid"].as_js_str()?;
        let start = id
            .to_string_lossy()
            .split_once("::")
            .map_or(0, |(s, _)| s.encode_utf16().count() + 2);
        let full_name = id.slice(start, id.len_utf16());
        let attempt = final_attempt(phases, mirrored)?;
        let setup = attempt.iter().copied().find(|e| e["when"] == "setup");
        // The body's own call is the verdict, not a subtest after it. But
        // pytest-retry marks the body of its last attempt as a subtest: if the
        // last own call is retried, the last call of all decides.
        let mut calls = attempt
            .iter()
            .rev()
            .copied()
            .filter(|e| e["when"] == "call");
        let last = calls.clone().next();
        let own = calls.find(|e| e["subtest"].as_bool() != Some(true));
        let call = own.filter(|e| e["outcome"] != "retried").or(last);
        let teardown = attempt.iter().copied().find(|e| e["when"] == "teardown")?;
        let first = setup.or(call).unwrap_or(teardown);
        // The last call reports the enclosing test. Earlier calls can add
        // errors, but a passed or skipped subtest never clears a failure.
        let mut errors = vec![];
        for event in attempt {
            match event["outcome"].as_str()? {
                "failed" => errors.push(error(event, self.root, self.base, item["name"].as_str())),
                "passed" | "skipped" | "retried" => {}
                _ => return None,
            }
        }
        let outcome = if !errors.is_empty() {
            Outcome::Fail
        } else if call.or(setup).is_some_and(|e| e["outcome"] == "skipped") {
            Outcome::Skip
        } else {
            Outcome::Pass
        };
        let location = location(self.root, self.rootdir, &first["location"], 1, Some(file));
        let failure = (!errors.is_empty())
            .then(|| describe_runner_failure(&self.roots, &errors, location.as_ref()));
        let duration_ms = phases
            .iter()
            .map(|p| {
                let seconds = match p["duration"] {
                    Value::Int(n) => n as f64,
                    Value::Real(n) => n,
                    _ => 0.0,
                };
                seconds * 1000.0
            })
            .sum();
        Some(CheckResult {
            full_name,
            outcome,
            duration_ms,
            location,
            errors,
            failure,
        })
    }
    fn collection_error(&self, events: &[&Value]) -> CommandFailure {
        let errors = events
            .iter()
            .map(|event| error(event, self.root, self.base, None))
            .collect::<Vec<_>>();
        CommandFailure {
            described: describe_runner_failure(&self.roots, &errors, None),
            errors,
        }
    }
}

/// File ids are root-relative; the plugin emits canonical absolute paths.
/// A final session record is neither necessary nor sufficient for a completed file.
pub fn read_batch(
    root: &Path,
    rootdir: &Path,
    temp: &Path,
    base: &Path,
    files: &[String],
    checks: &BTreeMap<String, Vec<String>>,
    input: &str,
) -> BatchReport {
    let files = files
        .iter()
        .map(|f| BatchFile::new(root, rootdir, f))
        .collect::<Vec<_>>();
    read_files(root, rootdir, temp, base, &files, checks, input)
}

pub(super) fn read_files(
    root: &Path,
    rootdir: &Path,
    temp: &Path,
    base: &Path,
    files: &[BatchFile],
    checks: &BTreeMap<String, Vec<String>>,
    input: &str,
) -> BatchReport {
    let roots = TempRoots::new(&[text(temp), text(&real(temp)), "/tmp".into()]);
    let context = Context {
        root,
        rootdir,
        base,
        roots,
    };
    let mut report = BatchReport::default();
    let mut graph = Graph::default();
    let events = parse_events(input).collect::<Vec<_>>();
    let mut phases: BTreeMap<&JsString, Vec<&Value>> = BTreeMap::new();
    let mut owners = Owners::new(root, rootdir, files);
    let mut failures = Failures::default();
    let mut collects = vec![];
    let mut failed_collectors = vec![];
    let mut finished_collection = false;
    let mut deselected = std::collections::BTreeSet::new();
    let mut items = None;
    let mut counts = &Value::Null;
    report.multiple_reporters = reporters::multiple(&events);
    for event in &events {
        match event["type"].as_str() {
            Some("session") => {
                report.session_finished = true;
                finished_collection = matches!(event["exitstatus"].as_i64(), Some(0 | 1 | 5));
            }
            Some("refused") => report.refused.extend(
                event["flags"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned),
            ),
            Some("collect") if event["outcome"] == "failed" => failed_collectors.push(event),
            Some("collect") => collects.push(event),
            Some("deselected") => {
                for id in event["nodeids"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    deselected.insert(resolve(rootdir, id.split("::").next().unwrap()));
                }
            }
            Some("focused") => counts = &event["files"],
            Some("collected") if items.is_none() => items = event["items"].as_array(),
            Some("phase") => {
                if event["outcome"] == "failed" {
                    failures.phase(event);
                }
                if let Some(id) = event["nodeid"].as_js_str() {
                    phases.entry(id).or_default().push(event);
                }
            }
            _ => graph.add(event),
        }
    }
    report.unmatched_failure = failures.unmatched() || !failed_collectors.is_empty();
    report.collection_failure = failed_collectors.first().map(|event| {
        context
            .collection_error(std::slice::from_ref(event))
            .described
            .summary
    });
    let Some(items) = items else { return report };
    let mirrored = report.multiple_reporters;
    if mirrored {
        let Some(agreed) = reporters::controller_reports(&events, items, &mut phases) else {
            return report;
        };
        failed_collectors = agreed;
    }
    for event in failed_collectors {
        failures.collector(event, &mut owners);
    }
    let copies = if mirrored { 2 } else { 1 };
    let mut assigned = BTreeMap::<_, Vec<_>>::new();
    for item in items {
        let Some(id) = item["nodeid"].as_js_str() else {
            return report;
        };
        if let Some(path) = failures.item(id, item, &mut owners) {
            let reports = phases.get(id).map_or(&[][..], Vec::as_slice);
            assigned.entry(path).or_default().push((id, item, reports));
        }
        if id
            .to_string_lossy()
            .as_bytes()
            .windows(6)
            .any(|s| s[..2].eq_ignore_ascii_case(b"0x") && s[2..].iter().all(u8::is_ascii_hexdigit))
        {
            report.address_ids.push(id.clone());
        }
    }
    for BatchFile {
        path: file,
        real: path,
        ..
    } in files
    {
        if owners.incomplete(path) {
            continue;
        }
        let own = assigned.remove(path.as_str()).unwrap_or_default();
        let Some(mut results) = own
            .iter()
            .map(|(id, item, reports)| Some((*id, context.join(item, file, reports, mirrored)?)))
            .collect::<Option<Vec<_>>>()
        else {
            // Discharge only a collector of this exact path, never a parent.
            failures.report_collector(path, false);
            for (id, _, reports) in own {
                failures.unfinished(id, reports);
            }
            continue;
        };
        let empty = results.is_empty();
        // A class skip does not prove that the file is empty. First require
        // the module report and rule out filtered items at every depth.
        let logical = root.join(file);
        let mut collectors = collects
            .iter()
            .copied()
            .filter(|e| e["path"] == path.as_str());
        let no_items = empty
            && !deselected.contains(&logical)
            && collectors.clone().all(|e| {
                e["hasItems"].as_bool() == Some(false)
                    && e["nodeid"].as_str().is_some_and(|id| {
                        resolve(rootdir, id.split("::").next().unwrap()) == logical
                    })
            })
            && collectors.clone().any(|e| {
                e["nodeid"].as_str().is_some_and(|id| !id.contains("::"))
                    && matches!(e["outcome"].as_str(), Some("passed" | "skipped"))
            });
        let skipped = collectors
            .find(|e| no_items && e["outcome"] == "skipped")
            .map(|e| {
                e["longrepr"]
                    .as_js_str()
                    .cloned()
                    .unwrap_or_else(|| "skipped".into())
            });
        let empty_collection = no_items && finished_collection;
        let focused = checks.get(file).map(|texts| {
            results.retain(|(_, r)| {
                texts
                    .iter()
                    .any(|t| r.full_name.to_string_lossy().contains(t))
            });
            Focused {
                collected: counts[path.as_str()]["collected"].as_i64(),
                matched: results.len(),
            }
        });
        if !results
            .iter()
            .all(|(id, r)| failures.report_phases(id, copies * r.errors.len()))
        {
            continue;
        }
        let failed = failures.report_collector(path, empty);
        let results: Vec<_> = results.into_iter().map(|(_, r)| r).collect();
        let observed = focused.is_none().then(|| graph.file(root, path));
        let duration_ms = results.iter().map(|r| r.duration_ms).sum::<f64>().round() as u64;
        report.completed.push(FileReport {
            empty_collection,
            path: file.clone(),
            results,
            skipped,
            focused,
            observed,
            duration_ms,
            file_error: failed.map(|events| context.collection_error(&events)),
        });
    }
    if let Some(event) = failures.unmatched_collector() {
        report.collection_failure = Some(
            context
                .collection_error(std::slice::from_ref(&event))
                .described
                .summary,
        );
    }
    report.unmatched_failure = failures.unmatched();
    if report.unmatched_failure {
        report
            .completed
            .retain(|f| f.file_error.is_some() || !f.results.is_empty());
    }
    if files.iter().any(|f| !checks.contains_key(&f.path)) {
        report.session = graph.session(root, files);
    }
    report
}
