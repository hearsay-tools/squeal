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
pub(super) fn final_attempt<'a>(phases: &'a [&Value], mirrored: bool) -> Option<&'a [&'a Value]> {
    let attempt = match phases.iter().rposition(|p| p["outcome"] == "rerun") {
        // Older single-reporter streams can omit setup, even the call.
        None if !mirrored && phases.len() <= 2 => return Some(phases),
        None => phases,
        // A raw failure in a discarded attempt is not a failure of the
        // final attempt, nor can we certify a pass over it.
        Some(last) if phases[..last].iter().any(|p| p["outcome"] == "failed") => return None,
        Some(last) => match &phases[last + 1..] {
            [p, rest @ ..] if p["when"] == "teardown" => rest,
            rest => rest,
        },
    };
    if phases.iter().any(|p| {
        !matches!(
            p["outcome"].as_str(),
            Some("passed" | "skipped" | "failed" | "rerun")
        )
    }) {
        return None;
    }
    let (teardown, body) = attempt.split_last()?;
    if teardown["when"] != "teardown" {
        return None;
    }
    // Subtests emit calls immediately. With pytest-rerunfailures, setup
    // is buffered until just before the outer call, otherwise it comes first.
    let index = body.iter().position(|p| p["when"] == "setup")?;
    let (before, rest) = body.split_at(index);
    let (setup, after) = rest.split_first()?;
    if setup["outcome"] != "passed" {
        return (body.len() == 1).then_some(attempt);
    }
    (!after.is_empty() && before.iter().chain(after).all(|p| p["when"] == "call"))
        .then_some(attempt)
}

/// xdist logs the same phases at the worker and the controller. No phase
/// carries a worker id. Require *two* matching, ordered streams for each
/// item, never a union of their phases. The exit and whole-batch checks
/// still apply in RunReport::merge.
pub(super) fn pair_xdist(
    events: &[Value],
    items: &[Value],
    phases: &mut BTreeMap<&JsString, Vec<&Value>>,
) -> bool {
    let mut starts = 0;
    let mut ends = 0;
    for event in events {
        match event["type"].as_str() {
            Some("start") => starts += 1,
            Some("session") => ends += 1,
            Some("collected") if event["items"].as_array().map(Vec::as_slice) != Some(items) => {
                return false;
            }
            _ => {}
        }
    }
    if starts != ends || items.len() != phases.len() {
        return false;
    }
    let mut seen = BTreeSet::new();
    for item in items {
        let Some(id) = item["nodeid"].as_js_str() else {
            return false;
        };
        let Some(reports) = phases.get_mut(id) else {
            return false;
        };
        if !seen.insert(id) {
            return false;
        }
        // Either copy can arrive first, but the next pending report must
        // match in every field, including the duration and diagnostic.
        let mut first = Vec::new();
        let mut matched = 0;
        for &report in reports.iter() {
            if first.get(matched) == Some(&report) {
                matched += 1;
            } else {
                first.push(report);
            }
        }
        if matched != first.len() {
            return false;
        }
        *reports = first;
    }
    true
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
            _ => self.ambiguous = true,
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
            Some(check) => check.items == 1 && check.phases == errors,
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

    pub fn unmatched(&self) -> bool {
        self.ambiguous || !self.checks.is_empty() || !self.collectors.is_empty()
    }
}
