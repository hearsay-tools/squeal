use super::BatchFile;
use squeal_json::{JsString, Value, parse};
use std::{collections::BTreeMap, path::Path};

/// The process may die mid-write. Only whole records can prove completion.
pub fn parse_events(text: &str) -> impl Iterator<Item = Value> + '_ {
    text.lines()
        .filter_map(|line| parse(line).ok())
        .filter(|v| v["type"].as_str().is_some())
}

#[derive(Default)]
struct FailedCheck {
    phases: usize,
    items: usize,
}

/// Outstanding failures, consumed only as their file and checks are published.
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

    pub fn collector(&mut self, event: &'a Value, files: &'a [BatchFile]) {
        let Some(path) = event["path"]
            .as_str()
            .map(Path::new)
            .filter(|p| p.is_absolute())
        else {
            self.ambiguous = true;
            return;
        };
        // A directory collector can explain a missing file only if it has
        // exactly one possible owner among the paths pinned before launch.
        let mut owners = files
            .iter()
            .filter(|f| Path::new(&f.real).starts_with(path));
        match (owners.next(), owners.next()) {
            (Some(owner), None) => {
                if self.collectors.insert(&owner.real, event).is_some() {
                    self.ambiguous = true;
                }
            }
            _ => self.ambiguous = true,
        }
    }

    pub fn item(&mut self, id: &JsString) {
        if let Some(check) = self.checks.get_mut(id) {
            check.items += 1;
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
