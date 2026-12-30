//! The list, the walk and their binding of each file, except what the mirror
//! proves is in the store already (032-554).
use super::{
    File, TestFileRef,
    lists::Lists,
    mirror::{Mirror, Shared, Walk},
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
}

impl<'a> Rows<'a> {
    pub fn new(tx: &'a Transaction<'_>, from: Source<'a>) -> Result<Self> {
        Ok(Self {
            lists: Lists::new(tx, from.at, from.worktree)?,
            walks: walks::Writer::new(tx)?,
            by: from.worktree.into(),
            owner: tx.prepare(
                "SELECT 1 FROM test_file_keys WHERE worktree_id=? AND project=? AND path=? AND key=?",
            )?,
            from,
        })
    }

    /// Ahead of the last transaction. `last` claims and binds what moved here.
    pub fn ahead(&mut self, mirror: &mut Mirror, file: &TestFileRef, row: &File) -> Result<()> {
        let old = mirror.files.get(file);
        let list = row.paths.sum();
        let same = old.is_some_and(|s| s.list == list);
        let walk = self.walk(old, file, row)?;
        if same && old.is_some_and(|s| s.walk == walk) {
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
        let old = mirror.files.get(file);
        let walk = self.walk(old, file, row)?;
        let shared = Shared {
            list: row.paths.sum(),
            by: Some(self.by.clone()),
            bound: walk.is_some() && row.has_view,
            walk,
        };
        if old == Some(&shared) {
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
            return Ok(());
        }
        if !(same && self.lists.claim(file)?) {
            self.lists.publish(file, row)?;
        }
        let walk = shared.walk.as_ref().filter(|_| shared.bound);
        let from = (self.from.worktree, self.from.at);
        self.walks.bind(from, file, walk)?;
        mirror.files.insert(file.clone(), shared);
        Ok(())
    }

    /// The walk of this row, if the store has exactly that one at its key.
    fn walk(
        &mut self,
        old: Option<&Shared>,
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
        let known = old.is_some_and(|s| s.walk.as_ref() == Some(&walk));
        let from = (walk.environment.as_str(), self.from.at);
        Ok((known || self.walks.store(from, file, key, packed)?).then_some(walk))
    }
}
