//! What a clone took from an export of another one, such as a CI run (018 D3,
//! 032-719). The rows of an import name `import:<id>` as their worktree and as
//! their run, and have no row in `runs`: `imports` has one row for each import,
//! written last, and `import_files` the key that each file's results went to.
//! `imports` and its siblings exist from the first import on.
use super::*;
use rusqlite::{OptionalExtension, Statement};
use squeal_keys::environment::KEY_FORMAT_VERSION;
use squeal_store::result_set::WHOLE_SETS;

const MARK: &str = "import:";

pub(super) fn id(mark: &str) -> Option<&str> {
    mark.strip_prefix(MARK)
}

fn exists(tx: &Transaction<'_>) -> Result<bool> {
    tx.prepare("SELECT 1 FROM sqlite_schema WHERE type='table' AND name='imports'")?
        .exists([])
}

/// In a witness this row stands for the run.
pub(super) fn record<'a>(tx: &'a Transaction<'_>) -> Result<Option<Statement<'a>>> {
    let sql = "SELECT id,header,file_hash,imported_at FROM imports WHERE id=?";
    exists(tx)?.then(|| tx.prepare(sql)).transpose()
}

/// Of one transaction. None in a store without an import.
pub(super) struct Imports<'a> {
    header: Statement<'a>,
    keyed: Statement<'a>,
}

impl<'a> Imports<'a> {
    pub fn new(tx: &'a Transaction<'_>) -> Result<Option<Self>> {
        if !exists(tx)? {
            return Ok(None);
        }
        Ok(Some(Self {
            header: tx.prepare("SELECT header FROM imports WHERE id=?")?,
            keyed: tx.prepare(
                "SELECT 1 FROM import_files WHERE import_id=? AND project=? AND path=? AND key=?",
            )?,
        }))
    }

    /// Whether this import ended and gave this file its results at this key, and
    /// its export left out each set that could have lost a row (032-719).
    pub fn gave(&mut self, id: &str, f: &TestFileRef, key: &str) -> Result<bool> {
        let header: Option<String> = self.header.query_row([id], |r| r.get(0)).optional()?;
        let header = header.and_then(|h| squeal_json::parse(&h).ok());
        let counts = header.is_some_and(|h| {
            h["keyFormat"].as_i64() == Some(KEY_FORMAT_VERSION)
                && h[WHOLE_SETS].as_bool() == Some(true)
        });
        Ok(counts && self.keyed.exists(params![id, f.project, f.path, key])?)
    }
}

/// Changes with each import and each one that a clean-up takes.
pub(crate) type Mark = Option<(i64, i64)>;

pub(crate) fn mark(tx: &Transaction<'_>) -> Result<Mark> {
    if !exists(tx)? {
        return Ok(None);
    }
    tx.query_row(
        "SELECT count(*),coalesce(max(imported_at),0) FROM imports",
        [],
        |r| Ok(Some((r.get(0)?, r.get(1)?))),
    )
}

/// Those of this JSON list of runs that are on record neither as a run nor as
/// an import.
pub(crate) fn lost(tx: &Transaction<'_>, runs: &str) -> Result<HashSet<String>> {
    let mut sql = String::from(
        "SELECT value FROM json_each(?) WHERE NOT EXISTS (SELECT 1 FROM runs WHERE id=value)",
    );
    if exists(tx)? {
        sql += " AND NOT EXISTS (SELECT 1 FROM imports WHERE id=substr(value,8)
            AND value GLOB 'import:*')";
    }
    tx.prepare(&sql)?.query_map([runs], |r| r.get(0))?.collect()
}
