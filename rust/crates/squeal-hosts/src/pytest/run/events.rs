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

    fn owner(&mut self, event: &Value, phases: &[&Value]) -> Option<&'a str> {
        let path = Path::new(event["path"].as_str()?);
        let collector = event["type"] == "collect";
        // Directory collectors are attributable only with a unique descendant.
        let mut candidates = self.files.iter().filter(|file| {
            let real = Path::new(&file.real);
            real == path || (collector && real.starts_with(path))
        });
        let owner = candidates
            .next()
            .map(|f| f.real.as_str())
            .filter(|_| path.is_absolute() && candidates.next().is_none());
        let mut valid = true;
        if let Some(id) = event["nodeid"].as_js_str() {
            let id = id.to_string_lossy();
            let file = id.split("::").next()?;
            let logical = resolve(self.rootdir, file);
            valid = self.agrees(owner, &logical);
            if !self.logical.contains_key(&logical) && (collector || id.contains("::")) {
                let real = owner?;
                let directory = collector && path != Path::new(real);
                valid = logical == Path::new(real)
                    || (directory
                        && self
                            .logical
                            .iter()
                            .any(|(p, &r)| r == real && p.starts_with(&logical)));
            }
        }
        // An imported test can have a source location outside the batch.
        for phase in std::iter::once(event).chain(phases.iter().copied()) {
            if let Some(name) = phase["location"]["path"].as_str() {
                valid &= self.agrees(owner, &resolve(self.rootdir, name));
            }
        }
        owner.filter(|_| valid)
    }

    fn agrees(&mut self, owner: Option<&str>, logical: &Path) -> bool {
        if let Some(&other) = self.logical.get(logical)
            && Some(other) != owner
        {
            // Even another passing test in A cannot prove A finished. Do not
            // discard independently attributable tests in the physical target B.
            self.incomplete.insert(other);
            return false;
        }
        true
    }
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

    pub fn collector(&mut self, event: &'a Value, owners: &mut Owners<'a>) {
        match owners.owner(event, &[]) {
            Some(path) if self.collectors.insert(path, event).is_none() => {}
            _ => self.ambiguous = true,
        }
    }

    pub fn item(
        &mut self,
        id: &JsString,
        item: &Value,
        phases: &[&Value],
        owners: &mut Owners<'a>,
    ) -> Option<&'a str> {
        if let Some(check) = self.checks.get_mut(id) {
            check.items += 1;
        }
        let owner = owners.owner(item, phases);
        self.ambiguous |= owner.is_none();
        owner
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
