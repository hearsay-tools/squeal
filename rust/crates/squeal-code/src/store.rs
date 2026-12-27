//! `code.sqlite` read as TypeScript's code store repositories read it (`src/core/code/store/`):
//! columns by name, each row decoded as `src/core/store/codec.ts` decodes it, so a row TypeScript
//! refuses is a [`StoreError::Decode`] here. Inside one read transaction ([`squeal_store::read`]).

use rusqlite::{Params, Row as SqlRow};
use squeal_json::Value;
use squeal_store::repos::Consumer;
use squeal_store::{Snapshot, StoreError};

/// A function's identity in the code store's `checks` table.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CodeCheck {
    pub path: String,
    pub qualified_name: String,
    pub occurrence: i64,
}

/// What a code state measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Measure {
    Complexity,
    Crap,
    Uncovered,
}

/// A code state's outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    Pass,
    Fail,
    Pending,
    Unknown,
}

/// How a consumer's view holds a state: by count, or told in full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    Count,
    Full,
    Still,
}

macro_rules! names {
    ($ty:ident { $($variant:ident = $name:literal),* $(,)? }) => {
        impl $ty {
            pub fn as_str(self) -> &'static str {
                match self { $($ty::$variant => $name),* }
            }
            fn parse(text: &str) -> Option<Self> {
                match text { $($name => Some($ty::$variant),)* _ => None }
            }
        }
    };
}

names!(Measure { Complexity = "complexity", Crap = "crap", Uncovered = "uncovered" });
names!(Outcome { Pass = "pass", Fail = "fail", Pending = "pending", Unknown = "unknown" });
names!(Told { Count = "count", Full = "full", Still = "still" });

/// A function's known state for one measure.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeState {
    pub check: CodeCheck,
    pub measure: Measure,
    pub outcome: Outcome,
    pub value: Option<f64>,
    pub threshold: Option<f64>,
    pub counted_at: i64,
    pub blob: String,
    pub changed_at: i64,
}

/// A worktree file the complexity pass keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeFile {
    pub path: String,
    pub blob: String,
    pub language: String,
    pub counter_version: i64,
    pub size: i64,
    pub revision: i64,
    pub too_big: bool,
}

/// The count of one blob: its functions and parse errors as stored (JSON).
#[derive(Debug, Clone, PartialEq)]
pub struct FileCount {
    pub functions: Value,
    pub errors: Value,
}

/// A recorded crossing of a check's state, as far as `code` reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeTransition {
    pub measure: Measure,
    pub to: Option<Outcome>,
    pub revision: i64,
}

/// One entry of a consumer's code view.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewEntry {
    pub check: CodeCheck,
    pub measure: Measure,
    pub outcome: Outcome,
    pub told: Told,
}

const LANGUAGES: [&str; 3] = ["typescript", "javascript", "python"];
const KINDS: [&str; 4] = ["first-seen-fail", "pass-to-fail", "fail-to-pass", "removed"];
const ORDER: &str = "ORDER BY c.path, c.qualified_name, c.occurrence";

/// The code store's repositories over one snapshot.
pub struct CodeReads<'s, 'c> {
    snapshot: &'s Snapshot<'c>,
}

impl<'s, 'c> CodeReads<'s, 'c> {
    pub fn new(snapshot: &'s Snapshot<'c>) -> Self {
        Self { snapshot }
    }

    fn bad(&self, column: &str, reason: impl Into<String>) -> StoreError {
        StoreError::Decode {
            store: self.snapshot.store().to_owned(),
            column: column.to_owned(),
            reason: reason.into(),
        }
    }

    fn query<T>(
        &self,
        sql: &str,
        params: impl Params,
        mut decode: impl FnMut(&Self, &SqlRow<'_>) -> Result<T, StoreError>,
    ) -> Result<Vec<T>, StoreError> {
        let conn = self.snapshot.connection();
        let mut statement = conn.prepare(sql).map_err(|e| self.snapshot.error(e))?;
        let mut rows = statement
            .query(params)
            .map_err(|e| self.snapshot.error(e))?;
        let mut out = Vec::new();
        while let Some(row) = rows.next().map_err(|e| self.snapshot.error(e))? {
            out.push(decode(self, row)?);
        }
        Ok(out)
    }

    fn text(&self, row: &SqlRow<'_>, column: &str) -> Result<String, StoreError> {
        match row.get_ref(column).map_err(|e| self.snapshot.error(e))? {
            rusqlite::types::ValueRef::Text(bytes) => {
                Ok(String::from_utf8_lossy(bytes).into_owned())
            }
            _ => Err(self.bad(column, "is not text")),
        }
    }

    fn one_of<T>(
        &self,
        row: &SqlRow<'_>,
        column: &str,
        parse: fn(&str) -> Option<T>,
    ) -> Result<T, StoreError> {
        let text = self.text(row, column)?;
        parse(&text).ok_or_else(|| self.bad(column, format!("has unexpected value {text}")))
    }

    fn integer(&self, row: &SqlRow<'_>, column: &str) -> Result<i64, StoreError> {
        match row.get_ref(column).map_err(|e| self.snapshot.error(e))? {
            rusqlite::types::ValueRef::Integer(n) => Ok(n),
            _ => Err(self.bad(column, "is not an integer")),
        }
    }

    /// `numOrNull` on a REAL column: a number, integer or real, or NULL.
    fn number_or_null(&self, row: &SqlRow<'_>, column: &str) -> Result<Option<f64>, StoreError> {
        match row.get_ref(column).map_err(|e| self.snapshot.error(e))? {
            rusqlite::types::ValueRef::Null => Ok(None),
            rusqlite::types::ValueRef::Integer(n) => Ok(Some(n as f64)),
            rusqlite::types::ValueRef::Real(x) => Ok(Some(x)),
            _ => Err(self.bad(column, "is not a number")),
        }
    }

    fn json(&self, row: &SqlRow<'_>, column: &str) -> Result<Value, StoreError> {
        let text = self.text(row, column)?;
        squeal_json::parse(&text).map_err(|e| self.bad(column, e.to_string()))
    }

    fn check(&self, row: &SqlRow<'_>) -> Result<CodeCheck, StoreError> {
        Ok(CodeCheck {
            path: self.text(row, "path")?,
            qualified_name: self.text(row, "qualified_name")?,
            occurrence: self.integer(row, "occurrence")?,
        })
    }

    /// Every state of the worktree, in `states.list`'s order: by path, name, occurrence, measure.
    pub fn states(&self, worktree_id: &str) -> Result<Vec<CodeState>, StoreError> {
        self.states_in(worktree_id, "states s", "")
    }

    /// Those that do not pass, of each measure, in the same order. A long-used
    /// store holds 200,000 that pass (032-1054). TypeScript's store has the
    /// index too; one that an older release made can lack it.
    pub fn states_not_passing(&self, worktree_id: &str) -> Result<Vec<CodeState>, StoreError> {
        let index = "SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = 'states_non_pass'";
        let indexed = !self.query(index, [], |_, _| Ok(()))?.is_empty();
        let from = if indexed {
            "states s INDEXED BY states_non_pass"
        } else {
            "states s"
        };
        self.states_in(worktree_id, from, "AND s.outcome != 'pass'")
    }

    fn states_in(
        &self,
        worktree_id: &str,
        from: &str,
        and: &str,
    ) -> Result<Vec<CodeState>, StoreError> {
        let sql = format!(
            "SELECT s.measure, s.outcome, s.value, s.threshold, s.counted_at, s.blob, s.changed_at,
               c.path, c.qualified_name, c.occurrence
             FROM {from} JOIN checks c ON c.id = s.check_id WHERE s.worktree_id = ?1 {and}
             {ORDER}, s.measure"
        );
        self.query(&sql, [worktree_id], |r, row| {
            Ok(CodeState {
                check: r.check(row)?,
                measure: r.one_of(row, "measure", Measure::parse)?,
                outcome: r.one_of(row, "outcome", Outcome::parse)?,
                value: r.number_or_null(row, "value")?,
                threshold: r.number_or_null(row, "threshold")?,
                counted_at: r.integer(row, "counted_at")?,
                blob: r.text(row, "blob")?,
                changed_at: r.integer(row, "changed_at")?,
            })
        })
    }

    /// The worktree's files by path (`files.list` without paths).
    pub fn files(&self, worktree_id: &str) -> Result<Vec<CodeFile>, StoreError> {
        let sql = "SELECT path, blob, language, counter_version, size, revision, too_big
             FROM files WHERE worktree_id = ?1 ORDER BY path";
        self.query(sql, [worktree_id], Self::file)
    }

    /// The worktree's files at `paths`, each once, by path (`files.list` with paths).
    pub fn files_at(
        &self,
        worktree_id: &str,
        paths: &[String],
    ) -> Result<Vec<CodeFile>, StoreError> {
        let list = squeal_json::to_string(&Value::from(paths));
        let sql = "SELECT path, blob, language, counter_version, size, revision, too_big
             FROM files WHERE worktree_id = ?1 AND path IN (SELECT value FROM json_each(?2))
             ORDER BY path";
        self.query(sql, (worktree_id, list), Self::file)
    }

    fn file(&self, row: &SqlRow<'_>) -> Result<CodeFile, StoreError> {
        let language = self.one_of(row, "language", |t| {
            LANGUAGES.contains(&t).then(|| t.to_owned())
        })?;
        Ok(CodeFile {
            path: self.text(row, "path")?,
            blob: self.text(row, "blob")?,
            language,
            counter_version: self.integer(row, "counter_version")?,
            size: self.integer(row, "size")?,
            revision: self.integer(row, "revision")?,
            too_big: self.integer(row, "too_big")? == 1,
        })
    }

    /// The count of `file`'s blob at its counter version; `None` when it is not stored.
    pub fn count(&self, file: &CodeFile) -> Result<Option<FileCount>, StoreError> {
        let sql = "SELECT language, functions, errors FROM counts
             WHERE blob = ?1 AND language = ?2 AND counter_version = ?3";
        let params = (&file.blob, &file.language, file.counter_version);
        let mut rows = self.query(sql, params, |r, row| {
            r.one_of(row, "language", |t| LANGUAGES.contains(&t).then_some(()))?;
            Ok(FileCount {
                functions: r.json(row, "functions")?,
                errors: r.json(row, "errors")?,
            })
        })?;
        Ok(if rows.is_empty() {
            None
        } else {
            Some(rows.swap_remove(0))
        })
    }

    /// The last transition of `check` for `measure` (`lastTransition`); every transition of the
    /// check is decoded, as `transitions.history` decodes them.
    pub fn last_transition(
        &self,
        worktree_id: &str,
        check: &CodeCheck,
        measure: Measure,
    ) -> Result<Option<CodeTransition>, StoreError> {
        let sql = "SELECT t.measure, t.kind, t.from_outcome, t.to_outcome, t.from_value,
               t.to_value, t.threshold, t.revision, t.at
             FROM transitions t JOIN checks c ON c.id = t.check_id
             WHERE t.worktree_id = ?1 AND c.path = ?2 AND c.qualified_name = ?3
               AND c.occurrence = ?4 ORDER BY t.id";
        let params = (
            worktree_id,
            &check.path,
            &check.qualified_name,
            check.occurrence,
        );
        let history = self.query(sql, params, |r, row| {
            r.one_of(row, "kind", |t| KINDS.contains(&t).then_some(()))?;
            let outcome = |column: &str| -> Result<Option<Outcome>, StoreError> {
                match row.get_ref(column).map_err(|e| r.snapshot.error(e))? {
                    rusqlite::types::ValueRef::Null => Ok(None),
                    _ => r.one_of(row, column, Outcome::parse).map(Some),
                }
            };
            outcome("from_outcome")?;
            r.number_or_null(row, "from_value")?;
            r.number_or_null(row, "to_value")?;
            r.number_or_null(row, "threshold")?;
            r.integer(row, "at")?;
            Ok(CodeTransition {
                measure: r.one_of(row, "measure", Measure::parse)?,
                to: outcome("to_outcome")?,
                revision: r.integer(row, "revision")?,
            })
        })?;
        Ok(history.into_iter().rev().find(|t| t.measure == measure))
    }

    /// `consumer`'s view entries that are not `pass` (`views.list`).
    pub fn views(&self, consumer: &Consumer) -> Result<Vec<ViewEntry>, StoreError> {
        let sql = format!(
            "SELECT v.measure, v.outcome, v.threshold, v.told, v.told_at,
               c.path, c.qualified_name, c.occurrence
             FROM views v JOIN checks c ON c.id = v.check_id
             WHERE v.worktree_id = ?1 AND v.session_id = ?2 AND v.agent_id = ?3
               AND v.outcome <> 'pass'
             {ORDER}, v.measure"
        );
        let params = (
            &consumer.worktree_id,
            &consumer.session_id,
            &consumer.agent_id,
        );
        self.query(&sql, params, |r, row| {
            r.number_or_null(row, "threshold")?;
            r.integer(row, "told_at")?;
            Ok(ViewEntry {
                check: r.check(row)?,
                measure: r.one_of(row, "measure", Measure::parse)?,
                outcome: r.one_of(row, "outcome", Outcome::parse)?,
                told: r.one_of(row, "told", Told::parse)?,
            })
        })
    }

    /// The code store's `meta` value at `key`.
    pub fn meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        self.snapshot.meta(key)
    }
}
