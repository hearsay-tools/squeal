//! 032-1347. What a run read counts for the keys of its test only if the walk
//! does not name it: a key has both. Each worktree of a clone has the record of
//! reads, so a name too many is an input of the test also where nothing imports
//! it. The stable release leaves the same names out (`observedGrowth`).
//! Left out is only what the run's own key had from the imports. In any doubt
//! the record says all: a name that is missing there would leave an old pass.
use super::*;
use crate::keying::loads;
use std::cell::OnceCell;

impl WorktreeEngine {
    /// Takes out of these rows of a run what the walks behind its keys name.
    /// The marks of a module stay, and one of an unnamed file is a read.
    pub(super) fn beyond_walks(&self, flight: usize, rows: &mut [Value]) {
        let leads = OnceCell::new();
        for row in rows {
            let Some(fields) = row.as_object() else {
                continue;
            };
            let list = |field: &str| {
                let names = row.get(field).and_then(Value::as_array);
                names.into_iter().flatten().filter_map(Value::as_str)
            };
            let marked: BTreeSet<_> = list("modules").chain(list("direct")).collect();
            let file = TestFileRef::from_json(&row["testFile"]);
            let walk = file.and_then(|file| self.imported(flight, &file, &marked));
            let walk = walk.unwrap_or_default();
            let leads = || leads.get_or_init(|| self.listing.leads(&self.ledger));
            let named = |path: &str| {
                let id = self.ledger.paths().lookup(path.as_bytes());
                // Behind a link the key also has the real file (032-613).
                id.is_some_and(|id| walk.contains(&id)) && leads().place(path).is_none()
            };
            let read: BTreeSet<_> = list("paths").collect();
            let mut paths: Vec<_> = list("paths").filter(|p| !named(p)).collect();
            paths.extend(marked.iter().filter(|p| !read.contains(*p) && !named(p)));
            if paths.len() == read.len() && paths.iter().all(|p| read.contains(p)) {
                continue;
            }
            let paths: Vec<_> = paths.into_iter().map(Value::from).collect();
            let mut fields = fields.clone();
            fields.insert("paths", paths);
            *row = Value::Object(fields);
        }
    }

    /// The modules that the key of this file had by its walk when the run was
    /// sent. None if that key is not the published one, or not surely true.
    /// An edit during the run is no doubt (032-1417): such a run has no result that
    /// a name could be missing for, and the next one says what it reads. If the
    /// run wrote the file itself, its result can count.
    fn imported(
        &self,
        flight: usize,
        file: &TestFileRef,
        marked: &BTreeSet<&str>,
    ) -> Option<HashSet<PathId>> {
        let f = &self.flights[flight];
        let id = self.inventory.id(&self.ledger, file)?;
        let index = self.inventory.index.as_ref()?;
        let key = index.get(&self.ledger, file)?;
        let ran = self.scheduler.selected(f.tier.id, id)?;
        if f.bar_all
            || f.by_run.contains(&id)
            || ran.key != key.key
            || self.tentative_inventory()
            || self.walks.unconfirmed.has(file)
        {
            return None;
        }
        let inputs: HashSet<_> = key.inputs.iter().copied().collect();
        if let Some(imports) = &key.imports {
            let modules = imports.iter().map(|i| i.path);
            return Some(modules.filter(|id| inputs.contains(id)).collect());
        }
        // An import with a computed name leaves the walk without its graph. What
        // it does name is then what the key had and the record has not. That
        // alone says what is code (`Keying::is_code`), so data stays.
        let project = index.projects.get(&file.project)?;
        let runner = &project.environment.descriptor.runner_name;
        let names = inputs.into_iter().filter(|id| {
            let code = || {
                let name = self.ledger.paths().resolve(*id);
                let name = name.and_then(|name| std::str::from_utf8(name).ok());
                name.is_some_and(|n| marked.contains(n) || loads(runner, Some(n.as_bytes())))
            };
            !self.keying.observed_path(&self.ledger, file, *id)
                && !key.declared.contains(id)
                && !project.optional.contains(id)
                && code()
        });
        Some(names.collect())
    }
}
