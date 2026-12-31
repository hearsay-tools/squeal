//! Immutable shared counts and the worktree-local file index.
use super::{CodeFile, Store};
use crate::count::{COUNTER_VERSION, CodeRange, FileCount, FunctionCount, Language};
use rusqlite::{Error, OptionalExtension, Result, Row, params};
use squeal_json::{Value, parse, to_string};
use std::collections::HashMap;

fn file(r: &Row) -> Result<CodeFile> {
    Ok(CodeFile {
        path: r.get("path")?,
        blob: r.get("blob")?,
        language: r.get("language")?,
        counter_version: r.get("counter_version")?,
        size: r.get("size")?,
        revision: r.get("revision")?,
        too_big: r.get("too_big")?,
    })
}
fn range(r: &Value) -> Option<CodeRange> {
    Some(CodeRange {
        start_line: r["startLine"].as_i64()?,
        start_column: r["startColumn"].as_i64()?,
        end_line: r["endLine"].as_i64()?,
        end_column: r["endColumn"].as_i64()?,
    })
}
fn function(f: &Value) -> Option<FunctionCount> {
    Some(FunctionCount {
        qualified_name: f["qualifiedName"].as_str()?.into(),
        occurrence: f["occurrence"].as_i64()?,
        range: range(&f["range"])?,
        body_hash: f["bodyHash"].as_str()?.into(),
        complexity: f["complexity"].as_i64()?,
        decisions: f["decisions"].as_object()?.clone(),
    })
}
fn decoded<T>(text: &str, key: &str, decode: fn(&Value) -> Option<T>) -> Result<Vec<T>> {
    parse(text)
        .ok()
        .and_then(|v| v.as_array()?.iter().map(decode).collect())
        .ok_or_else(|| {
            Error::InvalidColumnType(
                0,
                format!("counts.{key} invalid JSON data"),
                rusqlite::types::Type::Text,
            )
        })
}
/// Keep the v6 JSON opaque during both read and write transactions.
#[derive(Clone)]
pub(crate) struct CountRow {
    pub blob: String,
    pub language: String,
    version: i64,
    functions: String,
    errors: String,
}
impl CountRow {
    pub fn encode(count: &FileCount) -> Self {
        let json = count.json();
        Self {
            blob: count.blob.clone(),
            language: count.language.as_str().into(),
            version: count.counter_version,
            functions: to_string(&json["functions"]),
            errors: to_string(&json["errors"]),
        }
    }
    /// Without the decisions: no judgement reads them, and for a whole tree
    /// they are large.
    pub fn judged(&self) -> Result<FileCount> {
        self.decode().map(FileCount::judged)
    }
    fn decode(&self) -> Result<FileCount> {
        let language = match self.language.as_str() {
            "typescript" => Language::Typescript,
            "javascript" => Language::Javascript,
            "python" => Language::Python,
            _ => return Err(Error::InvalidParameterName(self.language.clone())),
        };
        Ok(FileCount {
            blob: self.blob.clone(),
            language,
            counter_version: self.version,
            functions: decoded(&self.functions, "functions", function)?,
            errors: decoded(&self.errors, "errors", range)?,
        })
    }
}
impl Store {
    pub fn count(&self, file: &CodeFile) -> Result<Option<FileCount>> {
        self.count_row(&file.blob, &file.language, file.counter_version)?
            .map(|row| row.decode())
            .transpose()
    }
    pub fn put_count(&self, count: &FileCount, at: i64) -> Result<()> {
        self.insert_count(&CountRow::encode(count), at)
    }
}
impl<C: super::Database> Store<C> {
    pub(crate) fn count_row(
        &self,
        blob: &str,
        language: &str,
        version: i64,
    ) -> Result<Option<CountRow>> {
        let sql = "SELECT functions, errors FROM counts WHERE blob=? AND language=? AND counter_version=?";
        self.db
            .query_cached(sql, params![blob, language, version], |r| {
                Ok(CountRow {
                    blob: blob.into(),
                    language: language.into(),
                    version,
                    functions: r.get(0)?,
                    errors: r.get(1)?,
                })
            })
            .optional()
    }
    /// Those of many blobs, in one walk. In a search by key SQLite takes each
    /// record that it passes with all its text: 591 MB for 5,462 files with
    /// 24 MB of it (032-1271). The `+` keeps the planner from that search.
    /// With `near` the blobs are neighbours: the walk goes from the first to
    /// the last, and takes the text of all between them.
    fn count_rows(&self, blobs: &[&str], near: bool) -> Result<Vec<CountRow>> {
        let ends = (blobs.iter().min(), blobs.iter().max());
        let (Some(first), Some(last)) = ends else {
            return Ok(Vec::new());
        };
        let list = to_string(&Value::Array(blobs.iter().map(|&b| b.into()).collect()));
        let version = COUNTER_VERSION;
        let from = if near { "blob" } else { "?1" };
        self.db
            .prepare(&format!(
                "SELECT blob, language, functions, errors FROM counts NOT INDEXED
                WHERE {from} BETWEEN ?1 AND ?2 AND +blob IN (SELECT value FROM json_each(?3))
                AND counter_version=?4",
            ))?
            .query_map(params![first, last, list, version], |r| {
                Ok(CountRow {
                    blob: r.get(0)?,
                    language: r.get(1)?,
                    version,
                    functions: r.get(2)?,
                    errors: r.get(3)?,
                })
            })?
            .collect()
    }
    /// Whether there is one, without a look at its text.
    pub(crate) fn counted(&self, blob: &str, language: &str, version: i64) -> Result<bool> {
        let sql = "SELECT 1 FROM counts INDEXED BY counts_keys
            WHERE blob=? AND language=? AND counter_version=?";
        let row = params![blob, language, version];
        let found = self.db.query_cached(sql, row, |_| Ok(())).optional()?;
        Ok(found.is_some())
    }
    /// By blob and language, those of this counter.
    pub(crate) fn counts_of(
        &self,
        blobs: &[&str],
        near: bool,
    ) -> Result<HashMap<(String, Language), CountRow>> {
        let rows = self.count_rows(blobs, near)?;
        let keyed = rows.into_iter().filter_map(|row| {
            let mut all = Language::ALL.into_iter();
            let lang = all.find(|l| l.as_str() == row.language)?;
            Some(((row.blob.clone(), lang), row))
        });
        Ok(keyed.collect())
    }
    pub(crate) fn insert_count(&self, count: &CountRow, at: i64) -> Result<()> {
        let sql =
            "INSERT INTO counts(blob, language, counter_version, functions, errors, counted_at)
            VALUES (?,?,?,?,?,?) ON CONFLICT DO NOTHING";
        self.db.execute_cached(
            sql,
            params![
                count.blob,
                count.language,
                count.version,
                count.functions,
                count.errors,
                at
            ],
        )?;
        Ok(())
    }
    pub fn files(&self, w: &str) -> Result<Vec<CodeFile>> {
        self.db
            .prepare("SELECT * FROM files WHERE worktree_id=? ORDER BY path")?
            .query_map([w], file)?
            .collect()
    }
    pub fn file(&self, w: &str, path: &str) -> Result<Option<CodeFile>> {
        self.db
            .query_cached(
                "SELECT * FROM files WHERE worktree_id=? AND path=?",
                [w, path],
                file,
            )
            .optional()
    }
    pub fn uncounted(&self, w: &str) -> Result<Vec<CodeFile>> {
        let sql =
            "SELECT * FROM files f WHERE worktree_id=? AND too_big=0 AND NOT EXISTS (SELECT 1 FROM
            counts c INDEXED BY counts_keys WHERE c.blob=f.blob AND c.language=f.language AND
            c.counter_version=f.counter_version) ORDER BY path";
        self.db.prepare(sql)?.query_map([w], file)?.collect()
    }
    pub fn put_file(&self, w: &str, f: &CodeFile) -> Result<()> {
        let sql =
            "INSERT INTO files(worktree_id, path, blob, language, counter_version, size, revision,
            too_big) VALUES (?,?,?,?,?,?,?,?) ON CONFLICT(worktree_id, path) DO UPDATE SET
            blob=excluded.blob, language=excluded.language,
            counter_version=excluded.counter_version, size=excluded.size,
            revision=excluded.revision, too_big=excluded.too_big";
        self.db.execute_cached(
            sql,
            params![
                w,
                f.path,
                f.blob,
                f.language,
                f.counter_version,
                f.size,
                f.revision,
                f.too_big
            ],
        )?;
        Ok(())
    }
    pub(crate) fn adopt_files(&self, w: &str, staged: &str) -> Result<usize> {
        self.db.execute(
            "INSERT INTO files(worktree_id, path, blob, language, counter_version,
            size, revision, too_big) SELECT ?, path, blob, language, counter_version, size,
            revision, too_big FROM files WHERE worktree_id=?
            ON CONFLICT(worktree_id, path) DO UPDATE SET blob=excluded.blob,
            language=excluded.language, counter_version=excluded.counter_version,
            size=excluded.size, revision=excluded.revision, too_big=excluded.too_big",
            [w, staged],
        )
    }
    pub fn remove_file(&self, w: &str, path: &str) -> Result<()> {
        self.db.execute_cached(
            "DELETE FROM files WHERE worktree_id=? AND path=?",
            [w, path],
        )?;
        Ok(())
    }
}
