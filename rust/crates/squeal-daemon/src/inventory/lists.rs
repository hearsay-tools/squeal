//! The list of paths of each test file. Keep the actual writer of a reused list.
use super::{File, TestFileRef};
use rusqlite::{Result, Statement, Transaction, params};

pub(super) struct Lists<'a> {
    put: Statement<'a>,
    claim: Statement<'a>,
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
            claim: tx.prepare(
                "UPDATE test_files SET complete=0,method='static imports plus declared inputs',
                 updated_at=?3,updated_by=?4 WHERE project=?1 AND path=?2",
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

    /// Nobody is the producer, so no reader trusts it.
    pub fn ahead(&mut self, file: &TestFileRef, row: &File) -> Result<()> {
        // The same length: a page that only holds paths stays as it is later.
        let nobody = "-".repeat(self.by.len());
        if self.put(file, row, &nobody, false)? {
            self.unpack(file)?;
        }
        Ok(())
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
