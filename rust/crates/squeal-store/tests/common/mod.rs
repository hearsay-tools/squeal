//! Test helpers: the contract files, a temporary directory, and the load procedure of
//! `test/contracts/store/README.md` ("Loading them into another database").

#![allow(dead_code)] // Each test file uses its own share of these helpers.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use rusqlite::types::Value as Sql;
use squeal_json::Value;
use squeal_store::StoreKind;

/// The text of `test/contracts/<name>`.
pub fn contract(name: &str) -> String {
    let path = format!(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../test/contracts/{}"),
        name
    );
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// A directory under the system's temporary directory, removed on drop.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(label: &str) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let name = format!(
            "squeal-store-{label}-{}-{}-{nanos}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One store's section of `schema.sql`.
pub struct Section {
    pub name: String,
    /// Pragmas and tables, in file order.
    pub tables: Vec<String>,
    /// Indexes, triggers and views, in file order.
    pub rest: Vec<String>,
}

/// `schema.sql` split into sections (`-- database: <file>`), each into entries: a blank line ends
/// an entry, and comment lines are dropped.
pub fn schema_sections(schema: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    let mut entry: Vec<&str> = Vec::new();
    let finish = |sections: &mut Vec<Section>, entry: &mut Vec<&str>| {
        let text = entry.join("\n").trim().to_owned();
        entry.clear();
        let Some(section) = sections.last_mut() else {
            return;
        };
        if text.is_empty() {
            return;
        }
        if text.starts_with("PRAGMA ") || text.starts_with("CREATE TABLE ") {
            section.tables.push(text);
        } else {
            section.rest.push(text);
        }
    };
    for line in schema.lines() {
        if let Some(name) = line.strip_prefix("-- database: ") {
            finish(&mut sections, &mut entry);
            sections.push(Section {
                name: name.to_owned(),
                tables: vec![],
                rest: vec![],
            });
        } else if line.trim().is_empty() {
            finish(&mut sections, &mut entry);
        } else if !line.starts_with("--") {
            entry.push(line);
        }
    }
    finish(&mut sections, &mut entry);
    sections
}

/// The kind of the store a section or a `rows.jsonl` line names.
pub fn kind_of(name: &str) -> StoreKind {
    StoreKind::ALL
        .into_iter()
        .find(|kind| kind.file_name() == name)
        .unwrap_or_else(|| panic!("no store named {name}"))
}

/// The section of `schema.sql` for `kind`.
pub fn section(kind: StoreKind) -> Section {
    schema_sections(&contract("store/schema.sql"))
        .into_iter()
        .find(|section| section.name == kind.file_name())
        .unwrap_or_else(|| panic!("schema.sql has no {}", kind.file_name()))
}

/// Writes `section`'s schema and its rows of `rows.jsonl` into a new database at `path`, by the
/// README's procedure: pragmas and tables, the rows but `sqlite_sequence`, then the dumped
/// `sqlite_sequence` rows in place of the counters the inserts set, then indexes and triggers.
pub fn load_section(section: &Section, rows: &str, path: &Path) -> Connection {
    let conn = Connection::open(path).unwrap();
    for entry in &section.tables {
        conn.execute_batch(entry)
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
    }
    let own: Vec<(String, Vec<(String, Value)>)> = rows
        .lines()
        .filter(|line| !line.is_empty())
        .filter_map(|line| {
            let Value::Object(dumped) = squeal_json::parse(line).unwrap() else {
                panic!("{line}")
            };
            let text = |key: &str| match dumped.get(key).and_then(Value::as_str) {
                Some(s) => s.to_owned(),
                None => panic!("{key}: {:?}", dumped.get(key)),
            };
            if text("db") != section.name {
                return None;
            }
            let Some(Value::Object(row)) = dumped.get("row") else {
                panic!("{line}")
            };
            let row = row
                .iter()
                .map(|(k, v)| (k.as_str().expect("a column name").to_owned(), v.clone()))
                .collect();
            Some((text("table"), row))
        })
        .collect();
    const SEQUENCE: &str = "sqlite_sequence";
    for (table, row) in own.iter().filter(|(table, _)| table != SEQUENCE) {
        insert(&conn, table, row);
    }
    if own.iter().any(|(table, _)| table == SEQUENCE) {
        conn.execute_batch("DELETE FROM sqlite_sequence").unwrap();
    }
    for (table, row) in own.iter().filter(|(table, _)| table == SEQUENCE) {
        insert(&conn, table, row);
    }
    for entry in &section.rest {
        conn.execute_batch(entry)
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
    }
    conn
}

/// A fresh file at `<dir>/<kind's file name>` loaded from the contract files.
pub fn load_store(dir: &Path, kind: StoreKind) -> PathBuf {
    let path = dir.join(kind.file_name());
    load_section(&section(kind), &contract("store/rows.jsonl"), &path)
        .close()
        .unwrap();
    path
}

fn insert(conn: &Connection, table: &str, row: &[(String, Value)]) {
    let columns: Vec<String> = row.iter().map(|(c, _)| format!("\"{c}\"")).collect();
    let marks: Vec<&str> = row.iter().map(|_| "?").collect();
    let sql = format!(
        "INSERT INTO \"{table}\" ({}) VALUES ({})",
        columns.join(", "),
        marks.join(", ")
    );
    let values: Vec<Sql> = row.iter().map(|(_, value)| bound(value)).collect();
    conn.execute(&sql, rusqlite::params_from_iter(values))
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

/// A typed `rows.jsonl` value bound as its storage class: integers as 64-bit integers, reals
/// as doubles (a whole real is written `{"real":3}`), blobs from hex.
fn bound(value: &Value) -> Sql {
    let Value::Object(typed) = value else {
        assert_eq!(*value, Value::Null, "an untyped value");
        return Sql::Null;
    };
    let (class, inner) = typed.iter().next().expect("one storage class");
    match (class.as_str().expect("a storage class"), inner) {
        ("integer", Value::Int(n)) => Sql::Integer(*n),
        ("real", Value::Int(n)) => Sql::Real(*n as f64),
        ("real", Value::Real(x)) => Sql::Real(*x),
        // Node binds a JavaScript string as TEXT through UTF-8, a lone surrogate as U+FFFD.
        ("text", Value::String(s)) => Sql::Text(s.to_string_lossy().into_owned()),
        ("blob", Value::String(hex)) => Sql::Blob({
            let hex = hex.as_str().expect("hex");
            (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect()
        }),
        other => panic!("rows.jsonl: unknown value {other:?}"),
    }
}
