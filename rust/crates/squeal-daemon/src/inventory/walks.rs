//! The first graph at a digest wins. Only bind the list to that graph if
//! the captured environment and compressed bytes actually agree.
use super::{File, Inventory, TestFileRef, Walk};
use rusqlite::{Result, Statement, Transaction, params};

pub(super) struct Writer<'a> {
    prior: Statement<'a>,
    insert: Statement<'a>,
    prune: Statement<'a>,
    bind: Statement<'a>,
    bound: Statement<'a>,
    unbind: Statement<'a>,
    fresh: bool,
}

impl<'a> Writer<'a> {
    pub fn new(tx: &'a Transaction<'_>) -> Result<Self> {
        Ok(Self {
            // Every file occurs once in this inventory. If there are no
            // imports yet, no file in this batch needs a lookup or a prune.
            fresh: !tx.prepare("SELECT 1 FROM test_file_imports")?.exists([])?,
            prior: tx.prepare(
                "SELECT key,environment,imports FROM test_file_imports WHERE project=? AND path=?",
            )?,
            insert: tx.prepare(
                "INSERT INTO test_file_imports(project,path,key,environment,imports,recorded_at)
                 VALUES (?,?,?,?,?,?)",
            )?,
            prune: tx.prepare(
                "DELETE FROM test_file_imports AS i WHERE project=? AND path=? AND key<>?
                 AND NOT EXISTS (SELECT 1 FROM test_file_keys k
                     WHERE k.key=i.key AND k.project=i.project AND k.path=i.path)",
            )?,
            bind: tx.prepare(
                "INSERT INTO test_file_list_walks
                 (project,path,key,walk_hash,list_updated_at,list_updated_by,recorded_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?5) ON CONFLICT(project,path) DO UPDATE SET
                 key=excluded.key,walk_hash=excluded.walk_hash,list_updated_at=excluded.list_updated_at,
                 list_updated_by=excluded.list_updated_by,recorded_at=excluded.recorded_at
                 WHERE list_updated_at<>excluded.list_updated_at OR list_updated_by<>excluded.list_updated_by
                    OR key<>excluded.key OR walk_hash<>excluded.walk_hash OR recorded_at<>excluded.recorded_at",
            )?,
            bound: tx.prepare("SELECT 1 FROM test_file_list_walks WHERE project=? AND path=?")?,
            unbind: tx.prepare("DELETE FROM test_file_list_walks WHERE project=? AND path=?")?,
        })
    }

    pub fn publish(&mut self, inv: &Inventory, file: &TestFileRef, row: &File) -> Result<()> {
        let id = [&file.project, &file.path];
        if let (Some(key), Some(walk)) = (&row.key, &row.walk)
            && self.store(inv, file, key, walk)?
            && row.has_view
        {
            self.bind.execute(params![
                file.project,
                file.path,
                key,
                walk.hash,
                inv.at,
                inv.worktree
            ])?;
        } else if self.bound.exists(id)? {
            self.unbind.execute(id)?;
        }
        Ok(())
    }

    fn store(
        &mut self,
        inv: &Inventory,
        file: &TestFileRef,
        key: &str,
        walk: &Walk,
    ) -> Result<bool> {
        let env = &inv.projects[&file.project].hash;
        let mut matches = None;
        let mut superseded = false;
        if !self.fresh {
            let mut rows = self.prior.query([&file.project, &file.path])?;
            while let Some(r) = rows.next()? {
                if r.get_ref(0)?.as_str()? == key {
                    matches = Some(
                        r.get_ref(1)?.as_str()? == env && r.get_ref(2)?.as_blob()? == walk.bytes,
                    );
                } else {
                    superseded = true;
                }
            }
        }
        if matches.is_none() {
            self.insert.execute(params![
                file.project,
                file.path,
                key,
                env,
                walk.bytes,
                inv.at
            ])?;
        }
        // Delisting must leave the last walk alone. A peer can still own an old key.
        if superseded {
            self.prune
                .execute([file.project.as_str(), &file.path, key])?;
        }
        Ok(matches.unwrap_or(true))
    }
}
