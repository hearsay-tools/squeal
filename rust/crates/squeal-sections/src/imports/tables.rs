//! The import tables of `store.sqlite` as status reads them: `src/core/store/imports.ts`
//! (`listImports`, `exportImports`, `importOfIdentity`, `listedImportFiles`,
//! `newestImportWithListedFiles`), `transfer-identities.ts` (`identityImports`) and
//! `transfer-rekeys.ts` (`importRekeys`). Each reads nothing when its tables are absent, as
//! TypeScript's `readable` does.

use std::collections::HashMap;

use rusqlite::types::ValueRef;
use squeal_json::Value;
use squeal_store::{Snapshot, StoreError};

use super::js::text_of;

/// One import, as `listImports` reads it.
#[derive(Debug, Clone)]
pub struct ImportRecord {
    pub id: String,
    /// The export's header, a shape `isHeader` accepts.
    pub header: Value,
    /// `Number(row.imported_at)`.
    pub imported_at: Value,
}

/// One exported test file of an import (`ImportFileRecord`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFile {
    pub import_id: String,
    pub project: String,
    pub path: String,
    pub key: String,
    pub environment: String,
    pub closure: String,
    pub observed: String,
}

impl ImportFile {
    /// `testFileId(file)`.
    pub fn id(&self) -> String {
        crate::keys::test_file_id(&self.project, &self.path)
    }
}

/// One import's rows of the listed files (`ListedImportFiles`).
#[derive(Debug, Clone, Default)]
pub struct Listed {
    pub stored: Vec<ImportFile>,
    pub exported: Vec<ImportFile>,
    pub further: Vec<ImportFile>,
}

/// Why a worktree's re-key kept the exported key (`RekeyRefusal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Commit,
    Unproven,
    Environment,
    Unlisted,
    List,
}

/// One worktree's re-key of one exported file (`ImportRekeyRecord`), the fields status reads.
#[derive(Debug, Clone)]
pub struct Rekey {
    pub import_id: String,
    pub project: String,
    pub path: String,
    pub key: Option<String>,
    pub environment: Option<String>,
    pub closure: Option<String>,
    pub observed: Option<String>,
    pub refused: Option<Refusal>,
}

const IMPORT_TABLES: [&str; 2] = ["imports", "import_files"];
const FILE_COLUMNS: &str =
    "f.import_id, f.project, f.path, f.key, f.environment, f.closure, f.observed";

/// Whether the store holds every `IMPORT_TABLES` table (`hasTables`).
fn readable(s: &Snapshot<'_>) -> Result<bool, StoreError> {
    for table in IMPORT_TABLES {
        if !s.has_table(table)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Runs `sql` with `params`, each row through `row`.
fn rows<T>(
    s: &Snapshot<'_>,
    sql: &str,
    params: impl rusqlite::Params,
    mut row: impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, StoreError> {
    let mut statement = s.connection().prepare(sql).map_err(|e| s.error(e))?;
    let mapped = statement
        .query_map(params, |r| row(r))
        .map_err(|e| s.error(e))?;
    mapped
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| s.error(e))
}

/// Column `i` as `String(row.x)`.
fn text(row: &rusqlite::Row<'_>, i: usize) -> rusqlite::Result<String> {
    Ok(text_of(row.get_ref(i)?))
}

/// Column `i` as `value === null ? null : String(value)`.
fn text_or_null(row: &rusqlite::Row<'_>, i: usize) -> rusqlite::Result<Option<String>> {
    let value = row.get_ref(i)?;
    Ok(match value {
        ValueRef::Null => None,
        other => Some(text_of(other)),
    })
}

fn import_file(row: &rusqlite::Row<'_>, from: usize) -> rusqlite::Result<ImportFile> {
    Ok(ImportFile {
        import_id: text(row, from)?,
        project: text(row, from + 1)?,
        path: text(row, from + 2)?,
        key: text(row, from + 3)?,
        environment: text(row, from + 4)?,
        closure: text(row, from + 5)?,
        observed: text(row, from + 6)?,
    })
}

/// Every import, newest first; a header this release cannot read is left out (`listImports`).
pub fn list_imports(s: &Snapshot<'_>) -> Result<Vec<ImportRecord>, StoreError> {
    if !readable(s)? {
        return Ok(Vec::new());
    }
    let sql = "SELECT id, header, imported_at FROM imports ORDER BY imported_at DESC, id";
    let found = rows(s, sql, [], |row| {
        let imported_at = match row.get_ref(2)? {
            ValueRef::Integer(n) => Value::from(n),
            ValueRef::Real(x) => Value::Real(x),
            other => Value::Real(text_of(other).trim().parse().unwrap_or(f64::NAN)),
        };
        let header = match row.get_ref(1)? {
            ValueRef::Text(bytes) => std::str::from_utf8(bytes).ok().map(str::to_owned),
            _ => None,
        };
        Ok((text(row, 0)?, header, imported_at))
    })?;
    Ok(found
        .into_iter()
        .filter_map(|(id, header, imported_at)| {
            let header = squeal_json::parse(&header?).ok().filter(is_header)?;
            Some(ImportRecord {
                id,
                header,
                imported_at,
            })
        })
        .collect())
}

/// `isHeader`: an export header's shape.
fn is_header(value: &Value) -> bool {
    let Some(h) = value.as_object() else {
        return false;
    };
    let is = |key: &str, test: fn(&Value) -> bool| h.get(key).is_some_and(test);
    let source_kind = h
        .get("source")
        .and_then(Value::as_object)
        .and_then(|source| source.get("kind"))
        .and_then(Value::as_str);
    is("squealVersion", |v| v.as_js_str().is_some())
        && is("keyFormat", |v| matches!(v, Value::Int(_) | Value::Real(_)))
        && is("commit", |v| v.as_js_str().is_some() || v.is_null())
        && is("dirty", |v| v.as_bool().is_some())
        && is("createdAt", |v| matches!(v, Value::Int(_) | Value::Real(_)))
        && matches!(source_kind, Some("local" | "github"))
}

/// By further identity, the import it belongs to (`identityImports`).
pub fn identity_imports(s: &Snapshot<'_>) -> Result<HashMap<String, String>, StoreError> {
    if !readable(s)? || !s.has_table("import_identities")? {
        return Ok(HashMap::new());
    }
    let pairs = rows(
        s,
        "SELECT id, import_id FROM import_identities",
        [],
        |row| Ok((text(row, 0)?, text(row, 1)?)),
    )?;
    Ok(pairs.into_iter().collect())
}

/// `exportImports`: `listImports` less the further identities of an import.
pub fn export_imports(
    s: &Snapshot<'_>,
    identities: &HashMap<String, String>,
) -> Result<Vec<ImportRecord>, StoreError> {
    let mut imports = list_imports(s)?;
    imports.retain(|i| !identities.contains_key(&i.id));
    Ok(imports)
}

/// `listedImportFiles`: the rows of the `listed` files of each of `ids`, in each reader's order.
pub fn listed_import_files(
    s: &Snapshot<'_>,
    ids: &[&str],
    listed: &str,
) -> Result<HashMap<String, Listed>, StoreError> {
    let mut out: HashMap<String, Listed> = HashMap::new();
    if !readable(s)? {
        return Ok(out);
    }
    let ids = squeal_json::to_string(&Value::Array(ids.iter().map(|&id| id.into()).collect()));
    let filter = "IN (SELECT value FROM json_each(?1))
        AND (f.project, f.path) IN
          (SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]') FROM json_each(?2))";
    let read = |table: &str| {
        let sql = format!(
            "SELECT {FILE_COLUMNS} FROM {table} f WHERE f.import_id {filter}
             ORDER BY f.import_id, f.project, f.path"
        );
        rows(s, &sql, (&ids, listed), |row| import_file(row, 0))
    };
    for file in read("import_files")? {
        out.entry(file.import_id.clone())
            .or_default()
            .stored
            .push(file);
    }
    if s.has_table("import_exported_files")? {
        for file in read("import_exported_files")? {
            out.entry(file.import_id.clone())
                .or_default()
                .exported
                .push(file);
        }
    }
    if s.has_table("import_identities")? {
        let sql = format!(
            "SELECT i.import_id, {FILE_COLUMNS} FROM import_identities i
             JOIN import_files f ON f.import_id = i.id
             WHERE i.import_id {filter}
             ORDER BY i.import_id, i.slot, f.project, f.path"
        );
        let found = rows(s, &sql, (&ids, listed), |row| {
            Ok((text(row, 0)?, import_file(row, 1)?))
        })?;
        for (of, file) in found {
            out.entry(of).or_default().further.push(file);
        }
    }
    Ok(out)
}

/// `newestImportWithListedFiles`: the first of `ids` with an `import_files` row of a listed file.
pub fn newest_import_with_listed_files(
    s: &Snapshot<'_>,
    ids: &[&str],
    listed: &str,
    any_listed: bool,
) -> Result<Option<String>, StoreError> {
    if ids.is_empty() || !any_listed || !readable(s)? {
        return Ok(None);
    }
    let ids = squeal_json::to_string(&Value::Array(ids.iter().map(|&id| id.into()).collect()));
    let sql = "SELECT imp.value AS import_id
     FROM json_each(?1) imp
     WHERE EXISTS (
       SELECT 1 FROM json_each(?2) f
       JOIN import_files r
         ON r.import_id = imp.value
        AND r.project = f.value->>'$[0]'
        AND r.path = f.value->>'$[1]'
     )
     ORDER BY imp.key
     LIMIT 1";
    let found = rows(s, sql, (&ids, listed), |row| text(row, 0))?;
    Ok(found.into_iter().next())
}

/// `importRekeys(store, worktreeId)`: the worktree's re-keys, by import, project and path.
pub fn import_rekeys(s: &Snapshot<'_>, worktree_id: &str) -> Result<Vec<Rekey>, StoreError> {
    if !s.has_table("import_rekeys")? {
        return Ok(Vec::new());
    }
    let sql = "SELECT import_id, project, path, key, environment, closure, observed, refused
        FROM import_rekeys WHERE worktree_id = ?1 ORDER BY import_id, project, path";
    rows(s, sql, [worktree_id], |row| {
        Ok(Rekey {
            import_id: text(row, 0)?,
            project: text(row, 1)?,
            path: text(row, 2)?,
            key: text_or_null(row, 3)?,
            environment: text_or_null(row, 4)?,
            closure: text_or_null(row, 5)?,
            observed: text_or_null(row, 6)?,
            // A reason a later release adds reads as a refusal of the list.
            refused: text_or_null(row, 7)?.map(|r| match r.as_str() {
                "commit" => Refusal::Commit,
                "unproven" => Refusal::Unproven,
                "environment" => Refusal::Environment,
                "unlisted" => Refusal::Unlisted,
                _ => Refusal::List,
            }),
        })
    })
}
