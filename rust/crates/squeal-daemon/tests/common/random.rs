//! For tests over random stores: repeatable choices, and results as a run of the
//! worktree itself records them.
use rusqlite::{Result, Transaction};

pub(crate) struct Random(u64);
impl Random {
    pub(crate) fn seeded(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15))
    }
    pub(crate) fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
    pub(crate) fn of<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

/// A run updates the rows of its checks in place, so they keep their births.
/// `record` deletes and inserts them, as a result of another worktree does.
pub(crate) fn in_place<T>(
    tx: &Transaction<'_>,
    root: &str,
    record: impl FnOnce() -> Result<T>,
) -> Result<T> {
    let sql = "SELECT check_id,id FROM state_born WHERE worktree_id=?";
    let births: Vec<(i64, i64)> = tx
        .prepare(sql)?
        .query_map([root], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_>>()?;
    let value = record()?;
    for (check, id) in births {
        let sql = "UPDATE state_born SET id=?3 WHERE worktree_id=?1 AND check_id=?2";
        tx.execute(sql, rusqlite::params![root, check, id])?;
    }
    Ok(value)
}
