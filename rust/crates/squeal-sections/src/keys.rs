//! `test_file_keys` rows of one worktree, as `store.testFileKeys.list(worktreeId)` reads them
//! (`src/core/store/repos/test-files.ts`): project then path, SQLite's byte order.

use squeal_store::{Row, Snapshot, StoreError};

/// One test file's key row (`TestFileKeyRecord`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestFileKey {
    pub project: String,
    pub path: String,
    /// `None` while the file cannot be keyed.
    pub key: Option<String>,
    pub revision: i64,
    /// `queued`, `running` or `None`.
    pub pending: Option<String>,
}

impl TestFileKey {
    /// `testFileId`: `<project>\0<path>`.
    pub fn id(&self) -> String {
        test_file_id(&self.project, &self.path)
    }
}

/// `testFileId(file)` (`src/core/keys/reverse-index.ts`).
pub fn test_file_id(project: &str, path: &str) -> String {
    format!("{project}\0{path}")
}

/// The worktree's key rows, by project then path.
pub fn test_file_keys(s: &Snapshot<'_>, worktree_id: &str) -> Result<Vec<TestFileKey>, StoreError> {
    let columns = ["project", "path", "key", "revision", "pending"];
    let tail = "WHERE worktree_id = ?1 ORDER BY project, path";
    s.select("test_file_keys", &columns, tail, [worktree_id])?
        .iter()
        .map(|row| decode(s, row))
        .collect()
}

fn decode(s: &Snapshot<'_>, row: &Row) -> Result<TestFileKey, StoreError> {
    let bad = |column: &str| StoreError::Decode {
        store: s.store().to_owned(),
        column: format!("test_file_keys.{column}"),
        reason: "unexpected type".to_owned(),
    };
    let text = |column: &str| row.get(column).and_then(|v| v.as_text()).map(str::to_owned);
    let nullable = |column: &str| match row.get(column) {
        Some(squeal_store::Stored::Null) | None => Ok(None),
        Some(v) => v
            .as_text()
            .map(|t| Some(t.to_owned()))
            .ok_or_else(|| bad(column)),
    };
    Ok(TestFileKey {
        project: text("project").ok_or_else(|| bad("project"))?,
        path: text("path").ok_or_else(|| bad("path"))?,
        key: nullable("key")?,
        revision: row
            .get("revision")
            .and_then(|v| v.as_integer())
            .ok_or_else(|| bad("revision"))?,
        pending: nullable("pending")?,
    })
}
