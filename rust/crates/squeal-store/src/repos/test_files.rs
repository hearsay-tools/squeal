//! `testFileKeys.list` (`src/core/store/repos/test-files.ts`) and test file identity.

use rusqlite::types::ValueRef;
use squeal_json::Value;

use crate::{Snapshot, StoreError};

/// `testFileId` (`src/core/keys/reverse-index.ts`).
pub fn test_file_id(project: &str, path: &str) -> String {
    format!("{project}\0{path}")
}

/// A test file: its project and path (`TestFileRef`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TestFileRef {
    pub project: String,
    pub path: String,
}

impl TestFileRef {
    pub fn new(project: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            project: project.into(),
            path: path.into(),
        }
    }

    /// `testFileId`: project and path joined by a NUL.
    pub fn id(&self) -> String {
        test_file_id(&self.project, &self.path)
    }

    pub fn json(&self) -> Value {
        squeal_json::object! { "project" => self.project.as_str(), "path" => self.path.as_str() }
    }

    /// A `{ project, path }` object; `None` when either is not a string.
    pub fn from_json(value: &Value) -> Option<Self> {
        Some(Self::new(
            value.get("project")?.as_str()?,
            value.get("path")?.as_str()?,
        ))
    }
}

/// A pending state's or a key row's phase (`PendingPhase`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PendingPhase {
    Queued,
    Running,
}

impl PendingPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            PendingPhase::Queued => "queued",
            PendingPhase::Running => "running",
        }
    }

    pub fn of(text: &str) -> Option<Self> {
        match text {
            "queued" => Some(PendingPhase::Queued),
            "running" => Some(PendingPhase::Running),
            _ => None,
        }
    }
}

/// A `test_file_keys` row (`TestFileKeyRecord`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestFileKey {
    pub test_file: TestFileRef,
    /// `None` for a file its runner could not key.
    pub key: Option<String>,
    pub revision: i64,
    pub pending: Option<PendingPhase>,
}

impl TestFileKey {
    pub fn id(&self) -> String {
        self.test_file.id()
    }
}

/// The revision of the row `k` of worktree `?1`. A whole listing leaves a row
/// that it does not change, and one of `meta` says which revision it listed
/// (032-1233). Another version that ends the worktree can leave that one, so it
/// counts only up to the newest revision.
pub const KEY_REVISION: &str = "max(k.revision, coalesce((
    SELECT CAST(value AS INTEGER) FROM meta
    WHERE key = 'dev.ledger.' || ?1 || '.listed' AND CAST(value AS INTEGER) <=
        (SELECT max(number) FROM revisions WHERE worktree_id = ?1)
), 0))";

/// All keys for one worktree, in SQLite project/path order. Decode the cursor directly so a
/// large listing never needs a second vector of untyped rows.
pub fn test_file_keys(s: &Snapshot<'_>, worktree_id: &str) -> Result<Vec<TestFileKey>, StoreError> {
    let mut statement = s
        .connection()
        .prepare(&format!(
            "SELECT project, path, key, {KEY_REVISION} AS revision, pending
             FROM test_file_keys k WHERE worktree_id = ?1 ORDER BY project, path"
        ))
        .map_err(|e| s.error(e))?;
    let mut rows = statement.query([worktree_id]).map_err(|e| s.error(e))?;
    let mut keys = Vec::new();
    while let Some(row) = rows.next().map_err(|e| s.error(e))? {
        keys.push(decode(s, row)?);
    }
    Ok(keys)
}

fn decode(s: &Snapshot<'_>, row: &rusqlite::Row<'_>) -> Result<TestFileKey, StoreError> {
    let bad = |column: &str, reason: &str| StoreError::Decode {
        store: s.store().to_owned(),
        column: column.to_owned(),
        reason: reason.to_owned(),
    };
    let get = |column: &str| row.get_ref(column).map_err(|e| s.error(e));
    let text_or_null = |column: &str| match get(column)? {
        ValueRef::Null => Ok(None),
        ValueRef::Text(bytes) => Ok(Some(String::from_utf8_lossy(bytes))),
        _ => Err(bad(column, "is not text")),
    };
    let text = |column: &str| text_or_null(column)?.ok_or_else(|| bad(column, "is not text"));
    let test_file = TestFileRef::new(text("project")?, text("path")?);
    let key = text_or_null("key")?.map(|key| key.into_owned());
    let revision = match get("revision")? {
        ValueRef::Integer(n) => n,
        ValueRef::Real(x) if x.fract() == 0.0 => x as i64,
        _ => return Err(bad("revision", "is not an integer")),
    };
    let pending = text_or_null("pending")?
        .map(|phase| {
            PendingPhase::of(&phase)
                .ok_or_else(|| bad("pending", &format!("has unexpected value {phase}")))
        })
        .transpose()?;
    Ok(TestFileKey {
        test_file,
        key,
        revision,
        pending,
    })
}
