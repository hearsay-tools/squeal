//! What a changed path is to a test file: its code, data or the settings.
use super::*;
use std::collections::HashSet;

/// Every folder that a changed path is in, as a listing names it.
pub(crate) fn folders(ledger: &Ledger, changed: &HashSet<PathId>) -> HashSet<Option<PathId>> {
    let mut all = HashSet::from([None]);
    for &path in changed {
        let mut name = ledger.paths().resolve(path).unwrap_or_default();
        while let Some(end) = name.iter().rposition(|&b| b == b'/') {
            name = &name[..end];
            all.extend(ledger.paths().lookup(name).map(Some));
        }
    }
    all
}

impl Keying {
    /// Which of the changed paths a run of this file has read.
    pub(crate) fn observed_of(
        &self,
        ledger: &Ledger,
        file: &TestFileRef,
        changed: &HashSet<PathId>,
    ) -> Vec<PathId> {
        let test = ledger.paths().lookup(file.path.as_bytes());
        let reads = test.and_then(|t| self.observed.files.get(&(file.project.clone(), t)));
        let paths = reads.into_iter().flat_map(|r| r.paths.iter().copied());
        paths.filter(|p| changed.contains(p)).collect()
    }

    /// Whether only its runner's settings or packages moved the key of this
    /// file: it names one of them that changed, and no other changed path. What
    /// it loads or reads itself is no setting here.
    pub(crate) fn by_settings(
        &self,
        ledger: &Ledger,
        file: &TestFileRef,
        index: &Index,
        old: Option<&FileKey>,
        changed: &HashSet<PathId>,
    ) -> bool {
        let Some(key) = index.get(ledger, file) else {
            return false;
        };
        let setting = |p| self.is_setting(ledger, file, index, p);
        let before = old.into_iter().flat_map(|k| k.inputs.iter());
        let mut named = key
            .inputs
            .iter()
            .chain(before)
            .filter(|p| changed.contains(p));
        let mut any = false;
        named.all(|&p| {
            any = true;
            setting(p)
        }) && any
            && old.is_none_or(|k| k.listings == key.listings && k.top == key.top)
    }

    /// This file names the path only as a setting or a package of its runner.
    pub(crate) fn is_setting(
        &self,
        ledger: &Ledger,
        file: &TestFileRef,
        index: &Index,
        p: PathId,
    ) -> bool {
        let Some(key) = index.get(ledger, file) else {
            return false;
        };
        let name = ledger.paths().resolve(p);
        let Some(name) = name.and_then(|n| str::from_utf8(n).ok()) else {
            return false;
        };
        let project = &index.projects[&file.project];
        let environment = &project.environment.descriptor;
        let known = || environment.files.iter().any(|f| f.0 == name);
        let walked = |i: &super::Imports| {
            i.path == p || i.static_paths.contains(&p) || i.dynamic.contains(&p)
        };
        (crate::install::lockfile(name) || known() || project.optional.contains(&p))
            && name != file.path
            && !key.declared.contains(&p)
            && !self.observed_path(ledger, file, p)
            && (key.imports.as_ref()).is_some_and(|i| !i.iter().any(|i| walked(i)))
    }

    /// Has a run of this file said that the test's own process wrote this name?
    pub(crate) fn rewrites(&self, ledger: &Ledger, file: &TestFileRef, path: PathId) -> bool {
        let Some(test) = ledger.paths().lookup(file.path.as_bytes()) else {
            return false;
        };
        let reads = self.observed.files.get(&(file.project.clone(), test));
        test != path && reads.is_some_and(|reads| reads.rewritten.contains(&path))
    }

    /// The test file, a module it loads or its configuration, not data that it
    /// reads or that the settings declare. The two can be one file: then code.
    /// An env file is data too: a test that writes one with every run rests.
    pub(crate) fn is_code(
        &self,
        ledger: &Ledger,
        file: &TestFileRef,
        index: &Index,
        path: PathId,
    ) -> bool {
        let Some(test) = ledger.paths().lookup(file.path.as_bytes()) else {
            return false;
        };
        let Some(key) = index.get(ledger, file) else {
            return false;
        };
        let walked = |i: &super::Imports| {
            i.path == path || i.static_paths.contains(&path) || i.dynamic.contains(&path)
        };
        if test == path || key.imports.iter().flat_map(|i| i.iter()).any(|i| walked(i)) {
            return true;
        }
        match self.observed.files.get(&(file.project.clone(), test)) {
            Some(reads) if reads.modules.contains(&path) => true,
            Some(reads) if reads.paths.contains(&path) => {
                let runner = &index.projects[&file.project].environment.descriptor;
                loads(&runner.runner_name, ledger.paths().resolve(path))
            }
            _ => {
                let env = &index.projects[&file.project].optional;
                !key.declared.contains(&path) && !env.contains(&path)
            }
        }
    }
}
