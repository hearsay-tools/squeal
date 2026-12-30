//! The list, the walk and their binding of each file, except what the mirror
//! proves is in the store already (032-554).
use super::{
    File, Inventory, TestFileRef,
    lists::Lists,
    mirror::{self, Mirror, Own, Shared, Walk},
    walks,
};
use rusqlite::{Result, Statement, Transaction};
use std::sync::Arc;

pub(super) struct Rows<'a> {
    inventory: &'a Inventory,
    lists: Lists<'a>,
    walks: walks::Writer<'a>,
    by: Arc<str>,
    owner: Statement<'a>,
    /// What this worktree published last.
    own: Own,
    /// PROBE: same, left, claimed, published; then written ahead, compared ahead; bytes of the last three writes
    pub n: [usize; 6],
    pub b: [usize; 3],
}

impl<'a> Rows<'a> {
    pub fn new(tx: &'a Transaction<'_>, inventory: &'a Inventory) -> Result<Self> {
        Ok(Self {
            inventory,
            lists: Lists::new(tx, inventory.at, &inventory.worktree)?,
            walks: walks::Writer::new(tx)?,
            by: inventory.worktree.as_str().into(),
            owner: tx.prepare(
                "SELECT 1 FROM test_file_keys WHERE worktree_id=? AND project=? AND path=? AND key=?",
            )?,
            own: mirror::own(&inventory.worktree),
            n: [0; 6],
            b: [0; 3],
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
        if self.leaves(file, row, walk.as_ref())? {
            return Ok(());
        }
        let by = if same {
            None
        } else {
            let w = self.lists.wrote;
            let by = self.lists.ahead(file, row, walk.as_ref())?;
            self.n[5] += 1;
            if self.lists.wrote > w {
                self.n[4] += 1;
                self.b[2] += self.lists.wrote - w;
            }
            by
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
        let mine = digest(row, walk.as_ref());
        let shared = Shared {
            list: row.paths.sum(),
            by: Some(self.by.clone()),
            bound: walk.is_some() && row.has_view,
            walk,
        };
        if old == Some(&shared) {
            self.n[0] += 1;
            self.own.insert(file.clone(), mine);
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
            self.n[1] += 1;
            self.own.insert(file.clone(), mine);
            return Ok(());
        }
        if self.leaves(file, row, shared.walk.as_ref())? {
            self.n[1] += 1;
            return Ok(());
        }
        if same && self.lists.claim(file)? {
            self.n[2] += 1;
            self.b[0] += if cfg!(test) { 0 } else { row.paths.text().len() };
        } else {
            self.n[3] += 1;
            self.b[1] += if cfg!(test) { 0 } else { row.paths.text().len() };
            self.lists.publish(file, row)?;
        }
        let walk = shared.walk.as_ref().filter(|_| shared.bound);
        self.walks.bind(self.inventory, file, walk)?;
        mirror.files.insert(file.clone(), shared);
        self.own.insert(file.clone(), mine);
        Ok(())
    }

    /// A worktree that has nothing new to tell of a file leaves the list to a
    /// peer that is still at the key it wrote it for (032-1221). Else two
    /// worktrees at different commits take every list from each other at each
    /// listing. It never makes a reader trust a list: that is by the writer.
    fn leaves(&mut self, file: &TestFileRef, row: &File, walk: Option<&Walk>) -> Result<bool> {
        Ok(row.key.is_some()
            && self.own.get(file) == Some(&digest(row, walk))
            && self.lists.live(file)?)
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

impl Drop for Rows<'_> {
    fn drop(&mut self) {
        mirror::keep_own(&self.by, std::mem::take(&mut self.own));
    }
}

/// Of everything that a publication says of a file.
fn digest(row: &File, walk: Option<&Walk>) -> [u8; 32] {
    let key = row.key.as_deref().unwrap_or("");
    let (environment, hash) = walk.map_or(("", ""), |w| (&w.environment, &w.hash));
    let view = if row.has_view { "view" } else { "" };
    let mut text = vec![];
    for part in [key, environment, hash, view] {
        text.extend_from_slice(part.as_bytes());
        text.push(0);
    }
    text.extend_from_slice(&row.paths.sum());
    squeal_keys::digest::sha256(&[&text])
}
