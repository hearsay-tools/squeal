//! 032-1343. Another worktree's run makes the list of a test longer, and its key
//! moves here, though nothing was edited. A result at the key of before stands
//! at the new one if each new file had the content that it has now:
//! - For a result from a CI run, the commit of that run says so. Taking an
//!   export goes by the same rule (`squeal-ci`, `transfer/keys.rs`).
//! - For one of a run of this process, the ledger says that the file has not
//!   moved since before the run.
use super::*;
use crate::revision::FileStat;
use squeal_worktree::WorktreeEnv;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// The blobs of the plain files among these names in a commit. Empty if it
/// cannot tell.
pub(super) type Committed =
    Arc<dyn Fn(&WorktreeEnv, &str, &[&str]) -> HashMap<String, String> + Send + Sync>;

/// A result that stands if its commit has these files as they are here.
struct Grown {
    file: TestFileRef,
    known: Known,
    /// None: it stands already.
    commit: Option<String>,
    added: Vec<(String, String)>,
}

impl WorktreeEngine {
    pub fn committed(
        &mut self,
        read: impl Fn(&WorktreeEnv, &str, &[&str]) -> HashMap<String, String> + Send + Sync + 'static,
    ) {
        self.remote.lookup.committed = Some(Arc::new(read));
    }

    /// What this worktree has for these files, whose keys have moved and for
    /// which the store has nothing, as results at the new keys.
    pub(super) fn carried<'a>(
        &self,
        index: &Index,
        moved: impl IntoIterator<Item = &'a (TestFileRef, String)>,
    ) -> Vec<(TestFileRef, Known)> {
        let (Some(read), Some(before)) = (&self.remote.lookup.committed, &self.inventory.index)
        else {
            return vec![];
        };
        if self.tentative_inventory() {
            return vec![];
        }
        let grown: Vec<_> = moved
            .into_iter()
            .filter_map(|(f, key)| self.grown(before, index, f, key))
            .collect();
        let mut names = BTreeMap::<&str, BTreeSet<&str>>::new();
        for g in &grown {
            if let Some(commit) = &g.commit {
                let added = g.added.iter().map(|(name, _)| name.as_str());
                names.entry(commit).or_default().extend(added);
            }
        }
        let blobs = names.into_iter().map(|(commit, names)| {
            let names: Vec<_> = names.into_iter().collect();
            (commit.to_owned(), read(&self.reg.env, commit, &names))
        });
        let blobs: HashMap<_, _> = blobs.collect();
        let stands = |g: &Grown| {
            g.commit.as_ref().is_none_or(|commit| {
                let blobs = &blobs[commit];
                (g.added.iter()).all(|(name, hash)| blobs.get(name) == Some(hash))
            })
        };
        let stand = grown.into_iter().filter(stands);
        stand.map(|g| (g.file, g.known)).collect()
    }

    fn grown(&self, before: &Index, index: &Index, f: &TestFileRef, key: &str) -> Option<Grown> {
        let known = self.outcomes.known(&self.ledger, f)?;
        let old = before.get(&self.ledger, f)?;
        if known.remote.is_some() || !self.whole(&old.key, known) || !self.counts_here(known) {
            return None;
        }
        let taken = known.run.run_id.starts_with("import:");
        let began = self.outcomes.began(&self.ledger, f);
        if !taken && (known.run.worktree != self.worktree || began.is_none()) {
            return None;
        }
        let environment = &index.projects[&f.project].environment.hash;
        let new = index.get(&self.ledger, f)?;
        let added = new.grown(&self.ledger, environment, f, &old.key, &old.inputs)?;
        // No test here had it as an input, so the last look at it can be older
        // than an edit, also than one that was taken back.
        let seen = |&id: &_| {
            let (record, name) = (self.ledger.record(id)?, self.ledger.paths().resolve(id)?);
            let name = std::str::from_utf8(name).ok()?;
            let now = FileStat::on_disk(&self.reg.env.root().join(name)).ok()??;
            (now == record.stat).then(|| (name.to_owned(), record.hash.to_string()))
        };
        let stood = |&id: &_| self.ledger.moved_at(id).is_some_and(|at| Some(at) <= began);
        let commit = match taken {
            // What was tested is not what the commit has.
            true if known.run.dirty => return None,
            true => Some(known.run.commit.clone()?),
            false if added.iter().all(stood) => None,
            false => return None,
        };
        let key = Some(key.to_owned());
        Some(Grown {
            file: f.clone(),
            known: Known {
                key,
                ..known.clone()
            },
            commit,
            added: added.iter().map(seen).collect::<Option<_>>()?,
        })
    }
}
