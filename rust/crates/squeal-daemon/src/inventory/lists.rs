//! The list of paths of each test file. Keep the actual writer of a reused list.
use super::{File, TestFileRef, mirror::Walk, own::Write};
#[cfg(test)]
thread_local! {
    /// Stored lists that this thread read to find their writer.
    pub(super) static READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
use rusqlite::{OptionalExtension, Result, Statement, Transaction, params};

pub(super) struct Lists<'a> {
    put: Statement<'a>,
    producer: Statement<'a>,
    claim: Statement<'a>,
    bound: Statement<'a>,
    peer: Statement<'a>,
    keeps: Statement<'a>,
    has_key: Statement<'a>,
    unbound: Statement<'a>,
    package: Statement<'a>,
    unpack: Statement<'a>,
    has_packages: bool,
    at: i64,
    by: &'a str,
}

impl<'a> Lists<'a> {
    pub fn new(tx: &'a Transaction<'_>, at: i64, by: &'a str) -> Result<Self> {
        Ok(Self {
            // A new timestamp or producer is observable even when the paths match.
            // Before the last transaction (?6=0), write only a list whose paths differ.
            put: tx.prepare(
                "INSERT INTO test_files(project,path,closure_paths,complete,method,updated_at,updated_by)
                 VALUES (?1,?2,?3,0,'static imports plus declared inputs',?4,?5)
                 ON CONFLICT(project,path) DO UPDATE SET closure_paths=excluded.closure_paths,
                    complete=0,method=excluded.method,updated_at=excluded.updated_at,updated_by=excluded.updated_by
                 WHERE (?6 AND (updated_at<>excluded.updated_at OR updated_by<>excluded.updated_by
                    OR complete<>0 OR method<>excluded.method)) OR closure_paths<>excluded.closure_paths",
            )?,
            producer: tx.prepare(
                "SELECT t.updated_by FROM test_files t JOIN test_file_list_walks w USING(project,path)
                 JOIN main.test_file_keys k ON k.worktree_id=t.updated_by AND k.project=t.project AND k.path=t.path
                 WHERE t.project=?1 AND t.path=?2 AND t.complete=0 AND t.method='static imports plus declared inputs'
                   AND w.key=?3 AND k.key=w.key AND w.walk_hash=?4 AND w.list_updated_by=t.updated_by
                   AND w.list_updated_at=t.updated_at AND w.recorded_at=t.updated_at
                   AND NOT EXISTS (SELECT 1 FROM test_file_list_package_views WHERE project=?1 AND path=?2)
                   AND NOT EXISTS (SELECT 1 FROM test_file_own_walks
                       WHERE worktree_id=t.updated_by AND project=?1 AND path=?2)",
            )?,
            claim: tx.prepare(
                "UPDATE test_files SET complete=0,method='static imports plus declared inputs',
                 updated_at=?3,updated_by=?4 WHERE project=?1 AND path=?2",
            )?,
            bound: tx.prepare(
                "SELECT 1 FROM test_file_list_walks w JOIN main.test_file_keys k
                     ON k.worktree_id=w.list_updated_by AND k.project=w.project AND k.path=w.path
                 WHERE w.project=?1 AND w.path=?2 AND w.list_updated_by<>?3 AND w.key=k.key",
            )?,
            peer: tx.prepare(
                "SELECT 1 FROM test_files t JOIN test_file_list_walks w USING(project,path)
                 JOIN main.test_file_keys k ON k.worktree_id=t.updated_by AND k.project=t.project AND k.path=t.path
                 WHERE t.project=?1 AND t.path=?2 AND t.updated_by<>?3
                   AND t.complete=0 AND t.method='static imports plus declared inputs'
                   AND w.key=k.key AND w.list_updated_by=t.updated_by
                   AND w.list_updated_at=t.updated_at AND w.recorded_at=t.updated_at
                   AND NOT EXISTS (SELECT 1 FROM test_file_list_package_views WHERE project=?1 AND path=?2)",
            )?,
            keeps: tx.prepare(
                "SELECT 1 FROM main.test_file_keys WHERE worktree_id=?3 AND project=?1 AND path=?2 AND key=?4",
            )?,
            has_key: tx.prepare(
                "SELECT 1 FROM test_file_keys WHERE worktree_id=?3 AND project=?1 AND path=?2 AND key IS ?4",
            )?,
            unbound: tx.prepare(
                "SELECT 1 FROM test_files t
                 JOIN test_file_keys k ON k.worktree_id=t.updated_by AND k.project=t.project AND k.path=t.path
                 WHERE t.project=?1 AND t.path=?2 AND t.updated_by=?3 AND k.key IS ?4 AND t.updated_at=?5
                   AND t.complete=0 AND t.method='static imports plus declared inputs'
                   AND NOT EXISTS (SELECT 1 FROM test_file_list_walks WHERE project=?1 AND path=?2)
                   AND NOT EXISTS (SELECT 1 FROM test_file_list_package_views WHERE project=?1 AND path=?2)",
            )?,
            // No package proof is captured. Only invalidate actual rows, not every
            // fresh file, and never rely on local membership to infer shared absence.
            has_packages: tx
                .prepare("SELECT 1 FROM test_file_list_package_views")?
                .exists([])?,
            package: tx
                .prepare("SELECT 1 FROM test_file_list_package_views WHERE project=? AND path=?")?,
            unpack: tx
                .prepare("DELETE FROM test_file_list_package_views WHERE project=? AND path=?")?,
            at,
            by,
        })
    }

    pub fn publish(&mut self, file: &TestFileRef, row: &File) -> Result<()> {
        self.put(file, row, self.by, true)?;
        self.unpack(file)
    }

    /// A changed list has no producer until publication. If the full text
    /// matched instead, recover the writer only for the exact bound walk.
    pub fn ahead(
        &mut self,
        file: &TestFileRef,
        row: &File,
        walk: Option<&Walk>,
    ) -> Result<Option<String>> {
        // The same length: a page that only holds paths stays as it is later.
        let nobody = "-".repeat(self.by.len());
        if self.put(file, row, &nobody, false)? {
            self.unpack(file)?;
            return Ok(None);
        }
        let Some(walk) = walk.filter(|_| row.has_view) else {
            return Ok(None);
        };
        let id = params![file.project, file.path, walk.key, walk.hash];
        self.producer.query_row(id, |r| r.get(0)).optional()
    }

    /// `of_a_peer` as far as the binding tells it. The writer of a row is behind
    /// its long text, so SQLite reads all of that to find it.
    pub fn bound_to_a_peer(&mut self, file: &TestFileRef) -> Result<bool> {
        self.bound.exists([&file.project, &file.path, self.by])
    }

    /// Whether another worktree wrote the stored list, at the key that it has
    /// in this transaction. Only the exact bound write counts.
    pub fn of_a_peer(&mut self, file: &TestFileRef) -> Result<bool> {
        #[cfg(test)]
        READ.set(READ.get() + 1);
        self.peer.exists([&file.project, &file.path, self.by])
    }

    /// What is left of `of_a_peer` when the mirror proves that `writer` wrote the
    /// stored list, bound to this key: that it has the key still. As there, one
    /// that only waits for its next listing has it.
    pub fn keeps(&mut self, file: &TestFileRef, writer: &str, key: &str) -> Result<bool> {
        let id = [&file.project, &file.path, writer, key];
        Ok(writer != self.by && self.keeps.exists(id)?)
    }

    /// Whether the writer still has the key that it had with this write.
    pub fn has_key(&mut self, file: &TestFileRef, write: &Write) -> Result<bool> {
        let id = params![file.project, file.path, write.by.as_ref(), write.key];
        self.has_key.exists(id)
    }

    /// `of_a_peer` for a list without a binding: it is this very write, and its
    /// writer has in this transaction the key that it had then, or none again.
    pub fn is_unbound(&mut self, file: &TestFileRef, write: &Write) -> Result<bool> {
        let id = params![
            file.project,
            file.path,
            write.by.as_ref(),
            write.key,
            write.at
        ];
        self.unbound.exists(id)
    }

    /// Become the producer of the stored list, without its text. False if the
    /// store has none.
    pub fn claim(&mut self, file: &TestFileRef) -> Result<bool> {
        let id = params![file.project, file.path, self.at, self.by];
        let claimed = self.claim.execute(id)? != 0;
        self.unpack(file)?;
        Ok(claimed)
    }

    fn put(&mut self, file: &TestFileRef, row: &File, by: &str, last: bool) -> Result<bool> {
        let text = row.paths.text();
        let row = params![file.project, file.path, text, self.at, by, last];
        Ok(self.put.execute(row)? != 0)
    }

    fn unpack(&mut self, file: &TestFileRef) -> Result<()> {
        let id = [&file.project, &file.path];
        if self.has_packages && self.package.exists(id)? {
            self.unpack.execute(id)?;
        }
        Ok(())
    }
}
