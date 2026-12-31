//! Complexity and coverage rounds serialize per worktree. Only the reserved
//! worktree is ever cleared, including after an interrupted stage or cleanup.
use super::StoreTx;
use rusqlite::{Error, Result, Transaction, params};

#[cfg(test)]
mod tests;

const CHUNK: usize = 512;

/// Up to the last key of the first `?2`. A list of the keys makes SQLite 3.55
/// read every state of the worktree, for each batch again (032-1307).
const STATES: &str = "DELETE FROM states WHERE worktree_id=?1 AND (check_id,measure) <=
    (SELECT check_id,measure FROM
        (SELECT check_id,measure FROM states WHERE worktree_id=?1
         ORDER BY check_id,measure LIMIT ?2)
     ORDER BY check_id DESC,measure DESC LIMIT 1)";

pub(crate) struct Recount {
    pub key: String,
    pub reset: usize,
}
impl Recount {
    // Size recovery from the snapshot, not the incoming round. A crash can
    // leave a much larger batch than the next one has to publish.
    pub fn read(db: &StoreTx, w: &str) -> Result<Self> {
        let key = format!("{w} recount");
        let rows: i64 = db.db.query_row(
            "SELECT max((SELECT count(*) FROM files WHERE worktree_id=?1),
                        (SELECT count(*) FROM states WHERE worktree_id=?1),
                        (SELECT count(*) FROM transitions WHERE worktree_id=?1))",
            [&key],
            |r| r.get(0),
        )?;
        Ok(Self {
            key,
            reset: Self::chunks(rows as usize),
        })
    }
    pub fn chunks(rows: usize) -> usize {
        rows.div_ceil(CHUNK)
    }
    pub fn clear(&self, tx: &Transaction<'_>) -> Result<()> {
        for sql in [
            "DELETE FROM files WHERE worktree_id=?1 AND path IN
                (SELECT path FROM files WHERE worktree_id=?1 LIMIT ?2)",
            STATES,
            "DELETE FROM transitions WHERE id IN
                (SELECT id FROM transitions WHERE worktree_id=?1 LIMIT ?2)",
        ] {
            tx.execute(sql, params![self.key, CHUNK as i64])?;
        }
        Ok(())
    }
    /// A partial or missing stage cannot stand in for the computed revision.
    pub fn check(&self, table: &str, adopted: usize, expected: usize) -> Result<()> {
        if adopted != expected {
            return Err(Error::InvalidParameterName(format!(
                "{}: adopted {adopted}/{expected} {table}",
                self.key
            )));
        }
        Ok(())
    }
}
