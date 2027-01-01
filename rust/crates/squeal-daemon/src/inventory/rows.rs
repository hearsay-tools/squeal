//! The list, the walk and their binding of each file, except what the mirror
//! proves is in the store already (032-554).
use super::{
    File, TestFileRef,
    lists::Lists,
    mirror::{Mirror, Shared, Walk},
    own::{Published, said},
    walks,
};
use rusqlite::{Result, Statement, Transaction};
use std::{collections::HashMap, sync::Arc};

/// Whose rows these are, and of when.
pub(super) struct Source<'a> {
    pub worktree: &'a str,
    pub at: i64,
    /// By project.
    pub environments: HashMap<&'a str, &'a str>,
}

pub(super) struct Rows<'a> {
    from: Source<'a>,
    lists: Lists<'a>,
    walks: walks::Writer<'a>,
    by: Arc<str>,
    owner: Statement<'a>,
    published: Published,
}

impl<'a> Rows<'a> {
    pub fn new(tx: &'a Transaction<'_>, from: Source<'a>, published: Published) -> Result<Self> {
        Ok(Self {
            lists: Lists::new(tx, from.at, from.worktree)?,
            walks: walks::Writer::new(tx)?,
            by: from.worktree.into(),
            owner: tx.prepare(
                "SELECT 1 FROM test_file_keys WHERE worktree_id=? AND project=? AND path=? AND key=?",
            )?,
            published,
            from,
        })
    }

    /// Ahead of the last transaction. `last` claims and binds what moved here.
    pub fn ahead(&mut self, mirror: &mut Mirror, file: &TestFileRef, row: &File) -> Result<()> {
        let walk = self.walk(mirror, file, row)?;
        let old = mirror.files.get(file);
        let list = row.paths.sum();
        let same = old.is_some_and(|s| s.list == list);
        if same && old.is_some_and(|s| s.walk == walk) {
            return Ok(());
        }
        // Only `last` decides: until then the peer can lose its key.
        if self.published.stands(file, &said(row, walk.as_ref()))
            && match self.published.unbound(file) {
                Some(write) => self.lists.has_key(file, &write)?,
                None => self.lists.bound_to_a_peer(file)?,
            }
        {
            return Ok(());
        }
        let by = if same {
            None
        } else {
            self.lists.ahead(file, row, walk.as_ref())?
        };
        let shared = Shared {
            list,
            bound: by.is_some(),
            by: by.map(Arc::from),
            walk,
        };
        // Preserve the candidate before `last` sees a withdrawn membership.
        mirror.moved(file, None, row.key.as_deref());
        mirror.files.insert(file.clone(), shared);
        Ok(())
    }

    /// A file with everything in place keeps it, with the time of its own
    /// write. Else both the list and the binding get this time: a binding
    /// counts only for the write that it names.
    pub fn last(&mut self, mirror: &mut Mirror, file: &TestFileRef, row: &File) -> Result<()> {
        let walk = self.walk(mirror, file, row)?;
        let old = mirror.files.get(file);
        let said = said(row, walk.as_ref());
        let shared = Shared {
            list: row.paths.sum(),
            by: Some(self.by.clone()),
            bound: walk.is_some() && row.has_view,
            walk,
        };
        if old == Some(&shared) {
            self.published.counts(file, said);
            return Ok(());
        }
        let same = old.is_some_and(|s| s.list == shared.list);
        // The mirror proves the list and its exact walk, not the producer's
        // current key. Withdrawal and removal change keys without touching
        // lists. Leave the actual writer and time only while readers can
        // still use that write. A missing walk proves no key at all.
        if same
            && let Some(old) = old
            && old.bound == shared.bound
            && old.walk == shared.walk
            && let (Some(by), Some(walk)) = (&old.by, &old.walk)
            && self
                .owner
                .exists([by.as_ref(), &file.project, &file.path, &walk.key])?
        {
            self.published.counts(file, said);
            return Ok(());
        }
        // Nothing of this file is new here since this worktree's own list was in
        // the store, and a peer needs the one that is there now (032-1221).
        if self.published.stands(file, &said)
            && match (self.published.unbound(file), old) {
                (Some(write), _) => self.lists.is_unbound(file, &write)?,
                (
                    None,
                    Some(Shared {
                        by: Some(by),
                        bound: true,
                        walk: Some(walk),
                        ..
                    }),
                ) => self.lists.keeps(file, by, &walk.key)?,
                (None, _) => self.lists.of_a_peer(file)?,
            }
        {
            return Ok(());
        }
        if !(same && self.lists.claim(file)?) {
            self.lists.publish(file, row)?;
        }
        let walk = shared.walk.as_ref().filter(|_| shared.bound);
        let from = (self.from.worktree, self.from.at);
        self.walks.bind(from, file, walk)?;
        self.published
            .wrote(file, walk.is_some(), row.key.as_deref());
        mirror.files.insert(file.clone(), shared);
        self.published.counts(file, said);
        Ok(())
    }

    pub fn whole(self, files: &HashMap<TestFileRef, File>) {
        self.published.whole(files);
    }

    /// The walk of this row, if the store has exactly that one at its key.
    fn walk(
        &mut self,
        mirror: &mut Mirror,
        file: &TestFileRef,
        row: &File,
    ) -> Result<Option<Walk>> {
        let (Some(key), Some(packed)) = (&row.key, &row.walk) else {
            return Ok(None);
        };
        let walk = Walk {
            key: key.clone(),
            environment: self.from.environments[file.project.as_str()].to_owned(),
            hash: packed.hash.clone(),
        };
        let is = match mirror.walks.holds(file, &walk) {
            Some(is) => is,
            None => {
                let from = (walk.environment.as_str(), self.from.at);
                let is = self.walks.store(from, file, key, packed)?;
                mirror.walks.answer(file, &walk, is);
                is
            }
        };
        Ok(is.then_some(walk))
    }
}
