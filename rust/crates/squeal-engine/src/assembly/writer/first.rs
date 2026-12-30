use super::*;

#[test]
fn shared_names_are_not_private_seeds() {
    for path in [
        "sub/package.json",
        "sub/vitest.config.mjs",
        "pnpm-lock.yaml",
        "node_modules/.package-lock.json",
    ] {
        assert!(!private(path), "{path}");
    }
    assert!(private("sub/data"));
}

fn private(name: &str) -> bool {
    scan::bytes_alone(name) && !lockfile(name)
}

impl WorktreeEngine {
    // The old index is no longer fresh: the reads themselves expired it.
    // `no_edit` still witnesses its other keys. Allow only new inputs of
    // the files being re-keyed, never an old absence that came to life.
    pub(super) fn first_withdrawal(
        &self,
        batch: &PendingPass,
        index: &Index,
        impact: &Impact,
    ) -> Option<Vec<TestFileRef>> {
        use crate::revision::Content;
        let pass = &batch.pass;
        let stage = pass.revision();
        if batch.changed()
            || !self.no_edit()
            || !self.can_grow_files()
            || self.ledger.head()? != stage.head()
            || !stage.changes().is_empty()
            || !impact.affected.is_empty()
            || !impact.listing_readers.is_empty()
            || !pass.redeclared().is_empty()
        {
            return None;
        }
        let peer = self
            .grown
            .iter()
            .map(|&id| self.inventory.file(&self.ledger, id));
        let local = self
            .flights
            .iter()
            .filter(|f| f.learned.is_some())
            .flat_map(|f| f.files.iter().cloned());
        let files: HashSet<_> = peer.chain(local).collect();
        let seeds = stage
            .updates()
            .iter()
            .filter(|u| u.record.as_ref() != self.ledger.record(u.path))
            .map(|u| u.path);
        let unseen = pass
            .unseen()
            .iter()
            .copied()
            .filter(|&id| self.ledger.hash(id) == Content::Unknown);
        let mut found = false;
        for id in seeds.chain(unseen) {
            let path = str::from_utf8(self.ledger.paths().require(id).ok()?).ok()?;
            if self.ledger.hash(id) != Content::Unknown
                || self.ledger.record(id).is_some()
                || !private(path)
                || !index.unclaimed(&self.ledger, id)
                || !files
                    .iter()
                    .any(|file| self.keying.observed_path(&self.ledger, file, id))
            {
                return None;
            }
            found = true;
        }
        if !found
            || self.settings_moved()
            || !index.installs_match(self.reg.env.root()).ok()?
            || !self.shared_stands(index, pass).ok()?
        {
            return None;
        }
        let mut files: Vec<_> = files.into_iter().collect();
        files.sort_unstable_by(|a, b| (&a.project, &a.path).cmp(&(&b.project, &b.path)));
        Some(files)
    }
}
