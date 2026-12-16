//! Immutable shared counts and the worktree-local file index.
use super::{CodeFile, Store};
use crate::count::{CodeRange, FileCount, FunctionCount, Language};
use rusqlite::{Error, OptionalExtension, Result, Row, params};
use squeal_json::{Value, parse, to_string};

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
fn decoded<T>(r: &Row, key: &str, decode: fn(&Value) -> Option<T>) -> Result<Vec<T>> {
    let text: String = r.get(key)?;
    parse(&text)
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
impl<C: std::ops::Deref<Target = rusqlite::Connection>> Store<C> {
    pub fn count(&self, file: &CodeFile) -> Result<Option<FileCount>> {
        let language = match file.language.as_str() {
            "typescript" => Language::Typescript,
            "javascript" => Language::Javascript,
            "python" => Language::Python,
            _ => return Err(Error::InvalidParameterName(file.language.clone())),
        };
        let sql = "SELECT functions, errors FROM counts WHERE blob=? AND language=? AND
            counter_version=?";
        self.db
            .prepare(sql)?
            .query_row(
                params![file.blob, file.language, file.counter_version],
                |r| {
                    Ok(FileCount {
                        blob: file.blob.clone(),
                        language,
                        counter_version: file.counter_version,
                        functions: decoded(r, "functions", function)?,
                        errors: decoded(r, "errors", range)?,
                    })
                },
            )
            .optional()
    }
    pub fn put_count(&self, count: &FileCount, at: i64) -> Result<()> {
        let json = count.json();
        let sql =
            "INSERT INTO counts(blob, language, counter_version, functions, errors, counted_at)
            VALUES (?,?,?,?,?,?) ON CONFLICT DO NOTHING";
        self.db.prepare(sql)?.execute(params![
            count.blob,
            count.language.as_str(),
            count.counter_version,
            to_string(&json["functions"]),
            to_string(&json["errors"]),
            at
        ])?;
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
            .prepare("SELECT * FROM files WHERE worktree_id=? AND path=?")?
            .query_row([w, path], file)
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
        self.db.prepare(sql)?.execute(params![
            w,
            f.path,
            f.blob,
            f.language,
            f.counter_version,
            f.size,
            f.revision,
            f.too_big
        ])?;
        Ok(())
    }
    pub fn remove_file(&self, w: &str, path: &str) -> Result<()> {
        self.db
            .prepare("DELETE FROM files WHERE worktree_id=? AND path=?")?
            .execute([w, path])?;
        Ok(())
    }
}
