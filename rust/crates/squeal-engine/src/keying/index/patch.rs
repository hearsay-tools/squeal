use super::*;
// All three sources of movement describe the same physical namespace.
// A moved listing names the directory itself, not the child that changed.
#[derive(Default)]
pub(super) struct PatchDelta {
    root_moved: bool,
    inodes: BTreeSet<u64>,
    exact: BTreeSet<PathId>,
    prefixes: BTreeSet<PathId>,
}

impl PatchDelta {
    pub(super) fn files(ledger: &Ledger, rev: &Staged, match_aliases: bool) -> io::Result<Self> {
        let mut delta = Self::default();
        for id in rev
            .changes()
            .iter()
            .map(|c| c.path)
            .chain(rev.touched().iter().copied())
        {
            delta.observe(ledger, Some(id))?;
        }
        // Every change or touch has an update. Exclude seeds and racy rereads.
        // A link can be introduced or retired, so either side is evidence.
        if match_aliases && !delta.exact.is_empty() {
            for update in rev
                .updates()
                .iter()
                .filter(|u| delta.exact.contains(&u.path))
            {
                for record in [ledger.record(update.path), update.record.as_ref()]
                    .into_iter()
                    .flatten()
                {
                    delta.inodes.insert(record.stat.inode);
                }
            }
        }
        Ok(delta)
    }

    pub(super) fn observe(&mut self, ledger: &Ledger, id: Directory) -> io::Result<()> {
        let Some(id) = id else {
            self.root_moved = true;
            return Ok(());
        };
        if self.exact.insert(id) {
            self.prefixes.insert(id);
            let mut name = path(ledger, id)?;
            while let Some((parent, _)) = name.rsplit_once('/') {
                if let Some(prefix) = ledger.paths().lookup(parent.as_bytes()) {
                    self.prefixes.insert(prefix);
                }
                name = parent;
            }
        }
        Ok(())
    }

    pub(super) fn affects(&self, key: &ProjectKey) -> bool {
        // Every named ancestor was recorded by the rooted walk. Root has
        // no path id. An interrupted walk cannot rule out any actual delta.
        if key.patch_unbounded {
            return self.root_moved || !self.exact.is_empty();
        }
        (self.root_moved && !key.patch_subtrees.is_empty())
            // Ledger stats lack device ids. Equal inode numbers may alias;
            // a missing inode cannot rule out any patch file.
            || (!key.patch_inodes.is_empty()
                && (self.inodes.contains(&0) || !key.patch_inodes.is_disjoint(&self.inodes)))
            || !key.patch_components.is_disjoint(&self.exact)
            || !key.patch_subtrees.is_disjoint(&self.prefixes)
    }
}
