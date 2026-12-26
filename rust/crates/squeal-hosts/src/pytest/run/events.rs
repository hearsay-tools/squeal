use super::{super::resolve, BatchFile};
use squeal_json::{JsString, Value, parse};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

/// The process may die mid-write. Only whole records can prove completion.
pub fn parse_events(text: &str) -> impl Iterator<Item = Value> + '_ {
    text.lines()
        .filter_map(|line| parse(line).ok())
        .filter(|v| v["type"].as_str().is_some())
}

/// pytest-rerunfailures may finish logging the discarded attempt after
/// `rerun`. Never borrow its teardown to complete the next attempt.
fn complete_attempt<'a>(
    attempt: &'a [&'a Value],
    phases: &'a [&'a Value],
    mirrored: bool,
) -> Option<&'a [&'a Value]> {
    let (teardown, body) = attempt.split_last()?;
    if teardown["when"] != "teardown" {
        return None;
    }
    // Older single-reporter streams can omit setup, never the call. This
    // exception applies only to the whole legacy stream, not a retry suffix.
    if !mirrored
        && phases.len() == 2
        && let [call, _] = phases
        && call["when"] == "call"
    {
        return (call["outcome"] != "retried").then_some(attempt);
    }
    // Subtests emit calls immediately. With pytest-rerunfailures, setup
    // is buffered until just before the outer call, otherwise it comes first.
    let index = body.iter().position(|p| p["when"] == "setup")?;
    let (before, rest) = body.split_at(index);
    let (setup, after) = rest.split_first()?;
    if setup["outcome"] != "passed" {
        return (body.len() == 1).then_some(attempt);
    }
    // pytest-retry shares setup and teardown. A retried call is not a verdict.
    let last = after.last()?;
    let body_call = after
        .iter()
        .any(|p| p["when"] == "call" && p["subtest"].as_bool() != Some(true));
    (body_call
        && last["outcome"] != "retried"
        && before.iter().all(|p| p["outcome"] != "retried")
        && before.iter().chain(after).all(|p| p["when"] == "call"))
    .then_some(attempt)
}

fn discarded_attempt(attempt: &[&Value], mirrored: bool) -> bool {
    let Some((teardown, body)) = attempt.split_last() else {
        return false;
    };
    if teardown["when"] != "teardown" {
        return false;
    }
    if mirrored {
        return teardown["outcome"] == "passed"
            && body.iter().enumerate().all(|(i, p)| {
                p["when"] == if i == 0 { "setup" } else { "call" }
                    && p["outcome"]
                        .as_str()
                        .is_some_and(|o| matches!(o, "passed" | "skipped" | "failed" | "rerun"))
            });
    }
    let Some(teardown_outcome) = teardown["outcome"].as_str() else {
        return false;
    };
    if !matches!(teardown_outcome, "passed" | "skipped" | "failed")
        || (teardown_outcome == "skipped" && !body.iter().any(|p| p["outcome"] == "failed"))
    {
        return false;
    }
    // flaky may finish an attempt after setup, or after a subtest call, without
    // reporting the outer call. A bare teardown is also a complete discarded
    // attempt. Any leading subtest calls belong to that same attempt.
    let Some(setup) = body.iter().position(|p| p["when"] == "setup") else {
        return body.is_empty()
            || body.iter().all(|p| {
                p["when"] == "call"
                    && p["subtest"].as_bool() == Some(true)
                    && p["outcome"]
                        .as_str()
                        .is_some_and(|o| matches!(o, "passed" | "skipped" | "failed" | "rerun"))
            });
    };
    body[..setup].iter().all(|p| {
        p["when"] == "call"
            && p["outcome"]
                .as_str()
                .is_some_and(|o| matches!(o, "passed" | "skipped" | "failed" | "rerun"))
    }) && body[setup..].iter().enumerate().all(|(i, p)| {
        p["when"] == if i == 0 { "setup" } else { "call" }
            && p["outcome"]
                .as_str()
                .is_some_and(|o| matches!(o, "passed" | "skipped" | "failed" | "rerun"))
    })
}

pub(super) fn final_attempt<'a>(phases: &'a [&Value], mirrored: bool) -> Option<&'a [&'a Value]> {
    if !phases.iter().all(|p| match p["outcome"].as_str() {
        Some("passed" | "skipped" | "failed" | "rerun") => true,
        Some("retried") => p["when"] == "call",
        _ => false,
    }) || phases.last().is_none_or(|p| p["when"] != "teardown")
    {
        return None;
    }
    let start = if let Some(last) = phases.iter().rposition(|p| p["outcome"] == "rerun") {
        let mut start = last + 1;
        // pytest-rerunfailures logs the discarded teardown after rerun.
        if phases.get(start).is_some_and(|p| p["when"] == "teardown") {
            start += 1;
        }
        start
    } else {
        // flaky suppresses discarded calls but still closes each attempt with
        // teardown. Validate every complete prefix before the final attempt.
        let mut start = 0;
        for (index, phase) in phases.iter().enumerate() {
            if phase["when"] == "teardown" && index + 1 < phases.len() {
                if !discarded_attempt(&phases[start..=index], mirrored) {
                    return None;
                }
                start = index + 1;
            }
        }
        start
    };
    let attempt = complete_attempt(phases.get(start..)?, phases, mirrored)?;
    // An earlier failure cannot be hidden by a later passing attempt. A final
    // failure remains the test's result and carries only its final-attempt data.
    if attempt.iter().all(|p| p["outcome"] != "failed")
        && phases[..start].iter().any(|p| p["outcome"] == "failed")
    {
        return None;
    }
    Some(attempt)
}

/// Both sides of the join are pinned before pytest starts. Resolve logical
/// names lexically: the filesystem may now say that A is a symlink to B.
pub(super) struct Owners<'a> {
    rootdir: &'a Path,
    files: &'a [BatchFile],
    logical: BTreeMap<PathBuf, &'a str>,
    incomplete: BTreeSet<&'a str>,
}

impl<'a> Owners<'a> {
    pub fn new(root: &Path, rootdir: &'a Path, files: &'a [BatchFile]) -> Self {
        let logical = files
            .iter()
            .map(|f| (root.join(&f.path), f.real.as_str()))
            .collect();
        Self {
            rootdir,
            files,
            logical,
            incomplete: BTreeSet::new(),
        }
    }

    pub fn incomplete(&self, path: &str) -> bool {
        self.incomplete.contains(path)
    }

    fn physical(&self, path: &Path, collector: bool) -> Option<&'a str> {
        // Directory collectors are attributable only with a unique descendant.
        let mut candidates = self.files.iter().filter(|file| {
            let real = Path::new(&file.real);
            real == path || (collector && real.starts_with(path))
        });
        let file = candidates.next()?;
        candidates.next().is_none().then_some(file.real.as_str())
    }

    fn owner(&mut self, event: &Value) -> Option<&'a str> {
        let collector = event["type"] == "collect";
        let path = event["path"]
            .as_str()
            .map(Path::new)
            .filter(|p| p.is_absolute());
        let owner = path.and_then(|p| self.physical(p, collector));
        // A phase location names the definition, not the collecting module.
        let Some(id) = event["nodeid"].as_js_str() else {
            return owner;
        };
        let id = id.to_string_lossy();
        let logical = resolve(self.rootdir, id.split("::").next()?);
        if let Some(expected) = self
            .logical
            .get(&logical)
            .copied()
            .or_else(|| self.physical(&logical, false))
        {
            if owner != Some(expected) {
                // Even a missing path invalidates the logical file's other
                // passes, but not independent items in a retargeted destination.
                self.incomplete.insert(expected);
                return None;
            }
            return owner;
        }
        if !collector && !id.contains("::") {
            return owner;
        }
        let real = owner?;
        let directory = collector
            && path? != Path::new(real)
            && self
                .logical
                .iter()
                .any(|(p, &r)| r == real && p.starts_with(&logical));
        if !directory {
            // An unknown node ID cannot certify the physical file from its other items.
            self.incomplete.insert(real);
            return None;
        }
        Some(real)
    }
}

#[derive(Default)]
struct FailedCheck {
    phases: usize,
    items: usize,
}

/// Outstanding failures, consumed only when their unique owner is known.
/// Neither an exit code nor a different file's failure can discharge one.
#[derive(Default)]
pub(super) struct Failures<'a> {
    checks: BTreeMap<&'a JsString, FailedCheck>,
    collectors: BTreeMap<&'a str, &'a Value>,
    unassigned_collector: Option<&'a Value>,
    ambiguous: bool,
}

impl<'a> Failures<'a> {
    pub fn phase(&mut self, event: &'a Value) {
        if let Some(id) = event["nodeid"].as_js_str() {
            self.checks.entry(id).or_default().phases += 1;
        } else {
            self.ambiguous = true;
        }
    }

    pub fn collector(&mut self, event: &'a Value, owners: &mut Owners<'a>) {
        match owners.owner(event) {
            Some(path) if self.collectors.insert(path, event).is_none() => {}
            _ => self.unassigned_collector = Some(event),
        }
    }

    pub fn item(
        &mut self,
        id: &JsString,
        item: &Value,
        owners: &mut Owners<'a>,
    ) -> Option<&'a str> {
        if let Some(check) = self.checks.get_mut(id) {
            check.items += 1;
        }
        let owner = owners.owner(item);
        self.ambiguous |= owner.is_none();
        owner
    }

    /// No result is published for this file, including its failed phases.
    pub fn unfinished(&mut self, id: &JsString, reports: &[&Value]) {
        // Multiple calls ending in teardown but without a setup cannot
        // establish that a failed call was part of the same attempt.
        if reports.len() > 2
            && reports.last().is_some_and(|p| p["when"] == "teardown")
            && !reports.iter().any(|p| p["when"] == "setup")
        {
            return;
        }
        if self.checks.get(id).is_some_and(|check| check.items == 1) {
            self.checks.remove(id);
        }
    }

    pub fn report_phases(&mut self, id: &JsString, errors: usize) -> bool {
        let matched = match self.checks.remove(id) {
            None => errors == 0,
            Some(check) => {
                check.items == 1
                    && if errors == 0 {
                        check.phases == 0
                    } else {
                        check.phases >= errors
                    }
            }
        };
        self.ambiguous |= !matched;
        matched
    }

    pub fn report_collector(&mut self, path: &str, empty: bool) -> Option<&'a Value> {
        let event = self.collectors.get(path)?;
        if empty || event["path"] == path {
            self.collectors.remove(path)
        } else {
            None
        }
    }

    pub fn unmatched_collector(&self) -> Option<&'a Value> {
        self.unassigned_collector
            .or_else(|| self.collectors.values().next().copied())
    }

    pub fn unmatched(&self) -> bool {
        self.ambiguous || !self.checks.is_empty() || self.unmatched_collector().is_some()
    }
}
