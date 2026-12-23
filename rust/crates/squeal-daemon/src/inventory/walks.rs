//! The first graph at a digest wins. Only bind the list to that graph if
//! the captured environment and compressed bytes actually agree.
use super::{Inventory, Packed, TestFileRef, mirror::Walk};
use rusqlite::{Result, Statement, Transaction, params};

pub(super) struct Writer<'a> {
    prior: Statement<'a>,
    insert: Statement<'a>,
    bind: Statement<'a>,
    bound: Statement<'a>,
    unbind: Statement<'a>,
    fresh: bool,
}

impl<'a> Writer<'a> {
    pub fn new(tx: &'a Transaction<'_>) -> Result<Self> {
        Ok(Self {
            // Every file occurs once in this inventory. If there are no
            // imports yet, no file in this batch needs a lookup.
            fresh: !tx.prepare("SELECT 1 FROM test_file_imports")?.exists([])?,
            prior: tx.prepare(
                "SELECT environment,imports FROM test_file_imports WHERE project=? AND path=? AND key=?",
            )?,
            insert: tx.prepare(
                "INSERT INTO test_file_imports(project,path,key,environment,imports,recorded_at)
                 VALUES (?,?,?,?,?,?)",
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

    /// Bind the list just written to this stored walk, or to none.
    pub fn bind(&mut self, inv: &Inventory, file: &TestFileRef, walk: Option<&Walk>) -> Result<()> {
        let id = [&file.project, &file.path];
        if let Some(walk) = walk {
            self.bind.execute(params![
                file.project,
                file.path,
                walk.key,
                walk.hash,
                inv.at,
                inv.worktree
            ])?;
        } else if self.bound.exists(id)? {
            self.unbind.execute(id)?;
        }
        Ok(())
    }

    /// Whether the store has exactly this walk at this key now.
    pub fn store(
        &mut self,
        inv: &Inventory,
        file: &TestFileRef,
        key: &str,
        walk: &Packed,
    ) -> Result<bool> {
        let env = &inv.projects[&file.project].hash;
        let mut matches = None;
        if !self.fresh {
            let mut rows = self.prior.query([&file.project, &file.path, key])?;
            if let Some(r) = rows.next()? {
                matches =
                    Some(r.get_ref(0)?.as_str()? == env && r.get_ref(1)?.as_blob()? == walk.bytes);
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
        Ok(matches.unwrap_or(true))
    }
}
