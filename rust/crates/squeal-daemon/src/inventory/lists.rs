//! The list of paths of each test file. The last worktree to publish wins.
use super::{File, TestFileRef};
use rusqlite::{Result, Statement, Transaction, params};

pub(super) struct Lists<'a> {
    put: Statement<'a>,
    package: Statement<'a>,
    unpack: Statement<'a>,
    has_packages: bool,
    at: i64,
    by: &'a str,
    last: bool,
}

impl<'a> Lists<'a> {
    /// Before the `last` transaction, write only a list whose paths differ.
    pub fn new(tx: &'a Transaction<'_>, at: i64, by: &'a str, last: bool) -> Result<Self> {
        Ok(Self {
            // A new timestamp or producer is observable even when the paths match.
            put: tx.prepare(
                "INSERT INTO test_files(project,path,closure_paths,complete,method,updated_at,updated_by)
                 VALUES (?1,?2,?3,0,'static imports plus declared inputs',?4,?5)
                 ON CONFLICT(project,path) DO UPDATE SET closure_paths=excluded.closure_paths,
                    complete=0,method=excluded.method,updated_at=excluded.updated_at,updated_by=excluded.updated_by
                 WHERE (?6 AND (updated_at<>excluded.updated_at OR updated_by<>excluded.updated_by
                    OR complete<>0 OR method<>excluded.method)) OR closure_paths<>excluded.closure_paths",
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
            last,
        })
    }

    pub fn publish(&mut self, file: &TestFileRef, row: &File) -> Result<()> {
        let wrote = self.put.execute(params![
            file.project,
            file.path,
            row.paths.text(),
            self.at,
            self.by,
            self.last
        ])?;
        let id = [&file.project, &file.path];
        if (wrote != 0 || self.last) && self.has_packages && self.package.exists(id)? {
            self.unpack.execute(id)?;
        }
        Ok(())
    }
}
