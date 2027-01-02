//! 032-1415. What a run said of the global setups of its projects, and which
//! changes a setup that failed can have made itself.
use super::*;
use std::collections::BTreeSet;
use std::os::unix::fs::MetadataExt;
use std::time::SystemTime;

impl Flight {
    /// The projects whose global setup failed, and those where it worked.
    pub(super) fn setups(&self, batch: &ResultBatch) -> (BTreeSet<u32>, BTreeSet<u32>) {
        let of = |named: &dyn Fn(&str) -> bool| {
            let pairs = batch.files.iter().zip(&self.tier.files);
            let pairs = pairs.filter(|(file, _)| named(&file.file.project));
            pairs.map(|(_, id)| id.project).collect()
        };
        let said = &batch.setups;
        let failed = |name: &str| {
            let mut of = said.moved.iter().chain(&said.failed);
            of.any(|(f, _)| f.project == name)
        };
        (of(&failed), of(&|name| said.started.contains(name)))
    }
}

/// In nanoseconds since 1970.
pub(super) fn now() -> Option<i128> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    now.ok().map(|at| at.as_nanos() as i128)
}

impl WorktreeEngine {
    /// A file whose tests have run with its present inputs waits for no setup: a
    /// run that somebody forced and that did not start takes no result away.
    pub(super) fn settle_held(&mut self) {
        let held: Vec<_> = self.scheduler.held_by_setup().collect();
        for id in held.into_iter().filter(|&id| self.inventory.contains(id)) {
            let file = self.inventory.file(&self.ledger, id);
            let index = self.inventory.index.as_ref();
            let key = index.and_then(|i| i.get(&self.ledger, &file));
            if key.is_some_and(|key| self.hit(&self.inventory, id, &file, key)) {
                let work = self.work(&self.inventory, id, &file);
                self.scheduler.cached(work);
            }
        }
    }

    /// The projects whose global setup starts with a file that changed: a setup
    /// file, what it imports, the configuration or an env file.
    pub(in crate::assembly) fn repaired(&self, rev: &crate::revision::Staged) -> BTreeSet<u32> {
        let changed = || rev.changes().iter().map(|c| c.path);
        let Some(index) = self.inventory.index.as_ref() else {
            return BTreeSet::new();
        };
        let projects = self.inventory.projects.iter();
        let of = projects.filter(|(name, _)| index.starts_project(&self.ledger, name, changed()));
        of.map(|(_, &id)| id).collect()
    }

    /// Was everything in this revision written before the last broken setup ended?
    /// It can write a file before it fails, and the change is seen after its run.
    /// Taken for an edit, it would start the setup again, for ever.
    pub(in crate::assembly) fn of_setup(&self, rev: &crate::revision::Staged) -> bool {
        let Some(end) = self.setup_failed_at else {
            return false;
        };
        let root = self.reg.env.root();
        let before = |path| {
            let Some(Ok(path)) = (self.ledger.paths().resolve(path)).map(str::from_utf8) else {
                return false;
            };
            // What is gone has changed the folder that it was in.
            let there =
                (Path::new(path).ancestors()).find_map(|p| root.join(p).symlink_metadata().ok());
            there.is_some_and(|m| {
                i128::from(m.ctime()) * 1_000_000_000 + i128::from(m.ctime_nsec()) <= end
            })
        };
        !rev.changes().is_empty() && rev.changes().iter().all(|c| before(c.path))
    }
}
