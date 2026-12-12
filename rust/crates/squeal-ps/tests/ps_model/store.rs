//! A fresh `store.sqlite` made from `test/contracts/store/schema.sql` with a case's rows, as
//! `squeal-presence`'s tests make one.

use std::fs;
use std::path::Path;

use rusqlite::Connection;
use rusqlite::types::Value as Sql;
use squeal_json::Value;

fn contract(name: &str) -> String {
    let path = format!(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../test/contracts/{}"),
        name
    );
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The `store.sqlite` section of `schema.sql`: pragmas and tables first, then the rest.
fn store_schema() -> Vec<String> {
    let schema = contract("store/schema.sql");
    let mut entries: Vec<String> = Vec::new();
    let mut entry: Vec<&str> = Vec::new();
    let mut inside = false;
    for line in schema.lines().chain([""]) {
        if let Some(name) = line.strip_prefix("-- database: ") {
            inside = name == "store.sqlite";
            continue;
        }
        if !inside {
            continue;
        }
        if line.trim().is_empty() {
            if !entry.is_empty() {
                entries.push(entry.join("\n"));
                entry.clear();
            }
        } else if !line.starts_with("--") {
            entry.push(line);
        }
    }
    let first = |e: &String| e.starts_with("PRAGMA ") || e.starts_with("CREATE TABLE ");
    let (mut tables, rest): (Vec<String>, Vec<String>) = entries.into_iter().partition(first);
    tables.extend(rest);
    tables
}

/// A store at `path` holding `rows` (`[{"table","row"}]`, typed as `rows.jsonl` types them;
/// placeholders already filled), at `path` (`at` names it in a failure).
pub fn make_store(path: &Path, rows: &Value, at: &str) {
    make_store_of(path, &store_rows(rows, at));
}

/// One row of a store: its table and its columns' bound values.
pub struct StoreRow {
    table: String,
    row: Vec<(String, Sql)>,
}

/// The rows at `at` (`[{"table","row"}]`), decoded in full (review wave-3c B4).
pub fn store_rows(rows: &Value, at: &str) -> Vec<StoreRow> {
    super::read::list(rows, at)
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let at = format!("{at}[{i}]");
            let table = super::read::text(
                super::read::field(line, "table", &at),
                &format!("{at}.table"),
            );
            let row =
                super::read::object(super::read::field(line, "row", &at), &format!("{at}.row"))
                    .iter()
                    .map(|(c, v)| {
                        let column = c.to_string_lossy().into_owned();
                        let value = bound(v, &format!("{at}.row.{column}"));
                        (column, value)
                    })
                    .collect();
            StoreRow { table, row }
        })
        .collect()
}

/// [`make_store`] of rows already decoded.
pub fn make_store_of(path: &Path, rows: &[StoreRow]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let conn = Connection::open(path).unwrap();
    let (pragmas, rest): (Vec<String>, Vec<String>) = store_schema()
        .into_iter()
        .partition(|e| e.starts_with("PRAGMA "));
    for entry in &pragmas {
        conn.execute_batch(entry)
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
    }
    conn.execute_batch("BEGIN").unwrap();
    for entry in &rest {
        conn.execute_batch(entry)
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
    }
    for StoreRow { table, row } in rows {
        let columns: Vec<String> = row.iter().map(|(c, _)| format!("\"{c}\"")).collect();
        let marks = vec!["?"; columns.len()].join(", ");
        let sql = format!(
            "INSERT INTO \"{table}\" ({}) VALUES ({marks})",
            columns.join(", ")
        );
        let values = row.iter().map(|(_, v)| v.clone());
        conn.execute(&sql, rusqlite::params_from_iter(values))
            .unwrap_or_else(|e| panic!("{sql}: {e}"));
    }
    conn.execute_batch("COMMIT").unwrap();
    conn.close().unwrap();
}

fn bound(value: &Value, at: &str) -> Sql {
    let Value::Object(typed) = value else {
        assert!(value.is_null(), "{at}: neither typed nor null: {value:?}");
        return Sql::Null;
    };
    assert_eq!(typed.len(), 1, "{at}: not one storage class: {value:?}");
    let (class, inner) = typed.iter().next().unwrap();
    match (class.as_str().unwrap(), inner) {
        ("integer", Value::Int(n)) => Sql::Integer(*n),
        ("real", Value::Int(n)) => Sql::Real(*n as f64),
        ("real", Value::Real(x)) => Sql::Real(*x),
        ("text", Value::String(s)) => Sql::Text(
            s.as_str()
                .unwrap_or_else(|| panic!("{at}: a lone surrogate"))
                .to_owned(),
        ),
        other => panic!("{at}: unknown stored value {other:?}"),
    }
}
