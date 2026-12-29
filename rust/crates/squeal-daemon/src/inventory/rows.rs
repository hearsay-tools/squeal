//! The list, the walk and their binding of each file, except what the mirror
//! proves is in the store already (032-554).
use super::{
    File, Inventory, TestFileRef,
    lists::Lists,
    mirror::{Mirror, Shared, Walk},
    walks,
};
use rusqlite::{Result, Transaction};
use std::sync::Arc;

pub(super) struct Rows<'a> {
    inventory: &'a Inventory,
    lists: Lists<'a>,
    walks: walks::Writer<'a>,
    by: Arc<str>,
}

impl<'a> Rows<'a> {
    pub fn new(tx: &'a Transaction<'_>, inventory: &'a Inventory) -> Result<Self> {
        Ok(Self {
            inventory,
            lists: Lists::new(tx, inventory.at, &inventory.worktree)?,
            walks: walks::Writer::new(tx)?,
            by: inventory.worktree.as_str().into(),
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
        if !same {
            self.lists.ahead(file, row)?;
        }
        let shared = Shared {
            list,
            by: None,
            walk,
            bound: false,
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
        if !(same && self.lists.claim(file)?) {
            self.lists.publish(file, row)?;
        }
        let walk = shared.walk.as_ref().filter(|_| shared.bound);
        self.walks.bind(self.inventory, file, walk)?;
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
            environment: self.inventory.projects[&file.project].hash.clone(),
            hash: packed.hash.clone(),
        };
        let known = old.is_some_and(|s| s.walk.as_ref() == Some(&walk));
        Ok((known || self.walks.store(self.inventory, file, key, packed)?).then_some(walk))
    }
}
