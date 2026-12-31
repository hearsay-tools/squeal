//! 032-1118. A peer can use the shared list while its producer still has the
//! same key. Keep that proof when the producer leaves. Remember the old key
//! before withdrawing it, but choose the next owner only once the entire
//! batch has withdrawn. One learned input can withdraw every peer's key.
use super::{Mirror, TestFileRef};
use rusqlite::{OptionalExtension, Params, Result, Transaction, params};

#[derive(Default)]
pub(crate) struct Handover<'a> {
    owned: Vec<(TestFileRef, String)>,
    one: Option<rusqlite::Statement<'a>>,
}

// Read through the withdrawing worktree's primary key, then the list's.
// Don't make an older binding match by renaming either side of it.
const OWNED: &str = "SELECT k.project,k.path,k.key FROM main.test_file_keys k
    CROSS JOIN test_files t USING(project,path)
    LEFT JOIN test_file_list_walks w USING(project,path)
    WHERE k.worktree_id=?1 AND k.key IS NOT NULL AND t.updated_by=k.worktree_id
    AND (w.key IS NULL OR (w.key=k.key AND w.list_updated_by=t.updated_by
        AND w.list_updated_at=t.updated_at AND w.recorded_at=t.updated_at))";

impl<'a> Handover<'a> {
    fn remember(
        owned: &mut Vec<(TestFileRef, String)>,
        stmt: &mut rusqlite::Statement<'_>,
        args: impl Params,
    ) -> Result<()> {
        let mut rows = stmt.query(args)?;
        while let Some(row) = rows.next()? {
            owned.push((
                TestFileRef {
                    project: row.get(0)?,
                    path: row.get(1)?,
                },
                row.get(2)?,
            ));
        }
        Ok(())
    }

    pub fn all(&mut self, tx: &Transaction<'_>, id: &str) -> Result<()> {
        Self::remember(&mut self.owned, &mut tx.prepare(OWNED)?, [id])
    }
    pub fn project(&mut self, tx: &Transaction<'_>, id: &str, project: &str) -> Result<()> {
        Self::remember(
            &mut self.owned,
            &mut tx.prepare(&format!("{OWNED} AND k.project=?2"))?,
            [id, project],
        )
    }
    pub fn file(
        &mut self,
        tx: &'a Transaction<'_>,
        id: &str,
        project: &str,
        path: &str,
    ) -> Result<()> {
        if self.one.is_none() {
            self.one = Some(tx.prepare(&format!("{OWNED} AND k.project=?2 AND k.path=?3"))?);
        }
        Self::remember(
            &mut self.owned,
            self.one.as_mut().unwrap(),
            [id, project, path],
        )
    }

    /// In this transaction only key rows and local state may have changed
    /// since `remember`. No peer means no writes, even for an entire clone.
    pub fn finish(self, tx: &Transaction<'_>) -> Result<()> {
        if self.owned.is_empty() {
            return Ok(());
        }
        let mut mirror = Mirror::take(tx)?;
        self.finish_into(tx, &mut mirror)?;
        mirror.keep(tx)
    }

    pub(super) fn finish_into(self, tx: &Transaction<'_>, mirror: &mut Mirror) -> Result<()> {
        if self.owned.is_empty() {
            return Ok(());
        }
        let mut peer = tx.prepare(
            "SELECT worktree_id FROM main.test_file_keys INDEXED BY test_file_keys_by_key
            WHERE key=?1 AND project=?2 AND path=?3 LIMIT 1",
        )?;
        let mut list =
            tx.prepare("UPDATE test_files SET updated_by=?1 WHERE project=?2 AND path=?3")?;
        let mut bind = tx.prepare(
            "UPDATE test_file_list_walks SET list_updated_by=?1 WHERE project=?2 AND path=?3",
        )?;
        for (file, key) in self.owned {
            let args = params![key, file.project, file.path];
            let Some(id) = peer.query_row(args, |r| r.get::<_, String>(0)).optional()? else {
                continue;
            };
            let args = params![id, file.project, file.path];
            list.execute(args)?;
            bind.execute(args)?;
            if let Some(shared) = mirror.files.get_mut(&file)
                && shared.by.is_some()
            {
                shared.by = Some(id.into());
            }
        }
        Ok(())
    }
}
