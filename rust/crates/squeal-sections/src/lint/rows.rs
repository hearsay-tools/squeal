//! The lint store's `states` and `transitions` rows of one worktree, as
//! `src/core/lint/store/states.ts` and `transitions.ts` read and decode them: a row TypeScript's
//! codec (`src/core/store/codec.ts`) refuses is a [`StoreError::Decode`] here, which loses the
//! lint block as TypeScript's `withLint` does.

use rusqlite::Row as SqlRow;
use rusqlite::types::ValueRef;
use squeal_store::{Snapshot, StoreError};

use super::records::TOOLS;

const OUTCOMES: [&str; 4] = ["pass", "fail", "pending", "unknown"];
const JUDGED: [&str; 2] = ["pass", "fail"];
const KINDS: [&str; 5] = [
    "first-seen-fail",
    "pass-to-fail",
    "fail-to-pass",
    "fail-changed",
    "removed",
];

/// A file's lint state (`LintKnownState`), the fields the status block reads.
#[derive(Debug, Clone, PartialEq)]
pub struct LintState {
    pub path: String,
    pub tool: String,
    pub outcome: String,
    pub stale: bool,
    pub reason: Option<String>,
}

impl LintState {
    /// `lintCheckName`: the path for ESLint, else path and tool apart by a NUL.
    pub fn name(&self) -> String {
        check_name(&self.path, &self.tool)
    }
}

/// A transition row (`LintTransitionRecord`), the fields the status block reads.
#[derive(Debug, Clone, PartialEq)]
pub struct LintTransition {
    pub path: String,
    pub tool: String,
    pub kind: String,
    pub revision: f64,
}

/// `lintCheckName`.
pub fn check_name(path: &str, tool: &str) -> String {
    if tool == "eslint" {
        path.to_owned()
    } else {
        format!("{path}\0{tool}")
    }
}

/// `store.states.list(worktreeId)`: by path, then tool.
pub fn states(lint: &Snapshot<'_>, worktree_id: &str) -> Result<Vec<LintState>, StoreError> {
    let sql = "SELECT s.*, c.path, c.tool FROM states s JOIN checks c ON c.id = s.check_id
               WHERE s.worktree_id = ?1 ORDER BY c.path, c.tool";
    query(lint, sql, &[&worktree_id as &dyn rusqlite::ToSql], |d| {
        let outcome = d.one_of("outcome", &OUTCOMES)?;
        // `judgedFrom`: only a judged outcome and revision make a judged result, whose key and
        // blob must then be text.
        let judged = !d.is_null("judged_outcome")?;
        if judged {
            d.one_of("judged_outcome", &JUDGED)?;
        }
        let revised = !d.is_null("judged_revision")?;
        if revised {
            d.number("judged_revision")?;
        }
        if judged && revised {
            d.text("judged_key")?;
            d.text_or_null("judged_fingerprint")?;
            d.text("judged_blob")?;
        }
        let state = LintState {
            path: d.text("path")?,
            tool: d.one_of("tool", &TOOLS)?,
            outcome,
            stale: d.number("stale")? != 0.0,
            reason: d.text_or_null("reason")?,
        };
        d.number("changed_at")?;
        Ok(state)
    })
}

/// `store.transitions.after(worktreeId, id)`: those after row id `cut`, oldest first.
pub fn transitions_after(
    lint: &Snapshot<'_>,
    worktree_id: &str,
    cut: f64,
) -> Result<Vec<LintTransition>, StoreError> {
    let sql = "SELECT t.*, c.path, c.tool FROM transitions t JOIN checks c ON c.id = t.check_id
               WHERE t.worktree_id = ?1 AND t.id > ?2 ORDER BY t.id";
    query(
        lint,
        sql,
        &[&worktree_id as &dyn rusqlite::ToSql, &cut],
        transition,
    )
}

/// `store.transitions.latest(worktreeId)`: each check's newest transition, oldest first.
pub fn transitions_latest(
    lint: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<Vec<LintTransition>, StoreError> {
    let sql = "SELECT t.*, c.path, c.tool FROM transitions t JOIN checks c ON c.id = t.check_id
               WHERE t.id IN (SELECT max(id) FROM transitions WHERE worktree_id = ?1
                              GROUP BY check_id)
               ORDER BY t.id";
    query(
        lint,
        sql,
        &[&worktree_id as &dyn rusqlite::ToSql],
        transition,
    )
}

/// `toRecord`: every column decoded as TypeScript does, `added` and `removed` parsed as JSON.
fn transition(d: Decoder<'_, '_, '_>) -> Result<LintTransition, StoreError> {
    let t = LintTransition {
        path: d.text("path")?,
        tool: d.one_of("tool", &TOOLS)?,
        kind: d.one_of("kind", &KINDS)?,
        revision: d.number("revision")?,
    };
    for column in ["added", "removed"] {
        let text = d.text(column)?;
        squeal_json::parse(&text).map_err(|e| d.bad(column, e.to_string()))?;
    }
    d.text("worktree_id")?;
    d.number("at")?;
    d.number("id")?;
    Ok(t)
}

fn query<T>(
    lint: &Snapshot<'_>,
    sql: &str,
    params: &[&dyn rusqlite::ToSql],
    decode: impl Fn(Decoder<'_, '_, '_>) -> Result<T, StoreError>,
) -> Result<Vec<T>, StoreError> {
    let conn = lint.connection();
    let mut statement = conn.prepare(sql).map_err(|e| lint.error(e))?;
    let mut rows = statement.query(params).map_err(|e| lint.error(e))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| lint.error(e))? {
        out.push(decode(Decoder { lint, row })?);
    }
    Ok(out)
}

/// One row's columns decoded as `src/core/store/codec.ts` decodes them.
#[derive(Clone, Copy)]
struct Decoder<'a, 's, 'c> {
    lint: &'a Snapshot<'c>,
    row: &'a SqlRow<'s>,
}

impl Decoder<'_, '_, '_> {
    fn bad(&self, column: &str, reason: String) -> StoreError {
        StoreError::Decode {
            store: self.lint.store().to_owned(),
            column: column.to_owned(),
            reason,
        }
    }

    fn value(&self, column: &str) -> Result<ValueRef<'_>, StoreError> {
        self.row.get_ref(column).map_err(|e| self.lint.error(e))
    }

    fn is_null(&self, column: &str) -> Result<bool, StoreError> {
        Ok(matches!(self.value(column)?, ValueRef::Null))
    }

    /// `str`.
    fn text(&self, column: &str) -> Result<String, StoreError> {
        match self.value(column)? {
            ValueRef::Text(bytes) => Ok(String::from_utf8_lossy(bytes).into_owned()),
            _ => Err(self.bad(column, "is not text".to_owned())),
        }
    }

    /// `strOrNull`.
    fn text_or_null(&self, column: &str) -> Result<Option<String>, StoreError> {
        if self.is_null(column)? {
            return Ok(None);
        }
        self.text(column).map(Some)
    }

    /// `num`: an integer or a real.
    fn number(&self, column: &str) -> Result<f64, StoreError> {
        match self.value(column)? {
            ValueRef::Integer(n) => Ok(n as f64),
            ValueRef::Real(x) => Ok(x),
            _ => Err(self.bad(column, "is not a number".to_owned())),
        }
    }

    /// `oneOf`.
    fn one_of(&self, column: &str, values: &[&str]) -> Result<String, StoreError> {
        let text = self.text(column)?;
        if values.contains(&text.as_str()) {
            Ok(text)
        } else {
            Err(self.bad(column, format!("has unexpected value {text}")))
        }
    }
}
