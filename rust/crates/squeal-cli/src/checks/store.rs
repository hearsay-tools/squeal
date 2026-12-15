//! The listing, revision and file verdicts from one short read transaction.
use squeal_policy::facts::PolicyFacts;
use squeal_states::{
    model::{Outcome, Validity},
    states::{class_of, read_worktree_states},
};
use squeal_store::{
    StoreKind,
    layout::{StorePaths, worktree_id_for},
    repos,
};
use std::{collections::HashSet, path::Path};

pub(super) struct StoreView {
    pub revision: Option<i64>,
    /// Indexed by PolicyFacts::owner_of, not by the config index (defaults have none).
    pub counts: Vec<Counts>,
    pub listed: HashSet<String>,
}

#[derive(Default, Clone)]
pub(super) struct Counts {
    pub files: usize,
    pub pass: usize,
    pub fail: usize,
    pub not_current: usize,
}

/// Like `withStatusStore`, missing, unreadable or busy past CLI_READ_RETRY_MS
/// all mean a policy-only listing, never an empty listing.
pub(super) fn read(root: &Path, common: &Path, view: &PolicyFacts) -> Option<StoreView> {
    let id = worktree_id_for(root).ok()?;
    squeal_store::read(&StorePaths::of(common).store, StoreKind::Main, |snapshot| {
        if repos::worktree(snapshot, &id)?.is_none() {
            return Ok(None);
        }
        let states = read_worktree_states(snapshot, &id)?;
        let mut counts = vec![Counts::default(); view.groups().len()];
        let mut listed = HashSet::new();
        for row in repos::test_file_keys(snapshot, &id)? {
            let file = &row.test_file;
            let path: Vec<_> = file.path.encode_utf16().collect();
            let count = &mut counts[view.owner_of(&file.project, &path)];
            // File and test checks only. Global setup checks can share this path.
            let own = states.file(&file.id()).map(|file| &file.checks);
            count.files += 1;
            if class_of(Some(&row), own) != Validity::Current {
                count.not_current += 1;
            } else if own.is_some_and(|t| t.outcome[Outcome::Fail.index()] > 0) {
                count.fail += 1;
            } else {
                count.pass += 1;
            }
            listed.insert(row.test_file.project);
        }
        let revision = repos::latest_revision(snapshot, &id)?.map(|r| r.number);
        Ok(Some(StoreView {
            revision,
            counts,
            listed,
        }))
    })
    .ok()
    .flatten()
}
