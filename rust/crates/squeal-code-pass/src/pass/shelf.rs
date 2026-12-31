//! The counts that all worktrees share, while a pass still counts.
use crate::{
    count::{COUNTER_VERSION, Language},
    store::{CountRow, Store, StoreTx},
};
use rusqlite::{Result, Transaction};
use std::collections::HashMap;

/// Counts that one part of a pass made. They depend on the bytes only, so they
/// stay true when the pass is replaced and must be stored then too.
pub struct Shelved {
    pub(super) rows: Vec<CountRow>,
    pub(super) at: i64,
}
type Key = (String, Language);
impl Shelved {
    /// One bounded writer job.
    pub fn apply(&self, tx: &Transaction<'_>) -> Result<()> {
        let db = StoreTx::new(tx);
        for row in &self.rows {
            db.insert_count(row, self.at)?;
        }
        Ok(())
    }
    pub(super) fn known(shelf: &mut dyn Shelf, keys: &[Key]) -> Result<Vec<bool>> {
        let mut known = Vec::new();
        shelf.read(&mut |tx| {
            let db = StoreTx::new(tx);
            let each = keys.iter();
            known = each
                .map(|(blob, lang)| db.counted(blob, lang.as_str(), COUNTER_VERSION))
                .collect::<Result<_>>()?;
            Ok(())
        })?;
        Ok(known)
    }
    pub(super) fn rows(shelf: &mut dyn Shelf, keys: &[Key]) -> Result<HashMap<Key, CountRow>> {
        let mut rows = HashMap::new();
        if !keys.is_empty() {
            let blobs = keys.iter().map(|(blob, _)| blob.as_str());
            shelf.read(&mut |tx| {
                rows = StoreTx::new(tx).counts_of(blobs.clone())?;
                Ok(())
            })?;
        }
        Ok(rows)
    }
}
/// Where a pass looks and stores between two parts. An error ends the pass;
/// it is right to give one when the pass is replaced.
pub trait Shelf {
    /// Calls `look` once, in a read of its own.
    fn read(&mut self, look: &mut dyn FnMut(&Transaction<'_>) -> Result<()>) -> Result<()>;
    /// Returns when `Shelved::apply` is committed.
    fn write(&mut self, counts: Shelved) -> Result<()>;
}
impl Shelf for &Store {
    fn read(&mut self, look: &mut dyn FnMut(&Transaction<'_>) -> Result<()>) -> Result<()> {
        self.snapshot(|tx| look(tx))
    }
    fn write(&mut self, counts: Shelved) -> Result<()> {
        Store::write(self, |tx| counts.apply(tx))
    }
}
