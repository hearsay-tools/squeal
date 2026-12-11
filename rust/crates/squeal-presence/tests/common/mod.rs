//! Test helpers: the golden file, a temporary directory, and a fresh `store.sqlite` made from
//! `test/contracts/store/schema.sql` with a case's rows.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rusqlite::Connection;
use rusqlite::types::Value as Sql;
use squeal_json::Value;
use squeal_presence::{Life, Probes, System};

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
        let name = format!(
            "squeal-presence-{label}-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(fs::canonicalize(&path).unwrap())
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

/// The `store.sqlite` section of `schema.sql`: its entries in file order, comments dropped, a
/// blank line ending an entry. Pragmas and tables first, then indexes and triggers.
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

/// A fresh store at `path` holding `rows` (`[{"table","row"}]`, typed as `rows.jsonl` types
/// them), `$FIXTURE` in a text value written as `fixture`.
pub fn make_store(path: &Path, rows: &[Value], fixture: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let conn = Connection::open(path).unwrap();
    let schema = store_schema();
    assert!(!schema.is_empty(), "schema.sql has no store.sqlite section");
    // Pragmas outside the transaction (a journal mode cannot change inside one), the rest in it.
    let (pragmas, rest): (Vec<&String>, Vec<&String>) =
        schema.iter().partition(|e| e.starts_with("PRAGMA "));
    for entry in pragmas {
        conn.execute_batch(entry)
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
    }
    conn.execute_batch("BEGIN").unwrap();
    for entry in rest {
        conn.execute_batch(entry)
            .unwrap_or_else(|e| panic!("{entry}: {e}"));
    }
    for line in rows {
        let table = line["table"].as_str().expect("a table");
        let Value::Object(row) = &line["row"] else {
            panic!("{line:?}")
        };
        let columns: Vec<String> = row
            .iter()
            .map(|(c, _)| format!("\"{}\"", c.as_str().unwrap()))
            .collect();
        let marks = vec!["?"; columns.len()].join(", ");
        let sql = format!(
            "INSERT INTO \"{table}\" ({}) VALUES ({marks})",
            columns.join(", ")
        );
        let values: Vec<Sql> = row.iter().map(|(_, v)| bound(v, fixture)).collect();
        conn.execute(&sql, rusqlite::params_from_iter(values))
            .unwrap_or_else(|e| panic!("{sql}: {e}"));
    }
    conn.execute_batch("COMMIT").unwrap();
    conn.close().unwrap();
}

fn bound(value: &Value, fixture: &Path) -> Sql {
    let Value::Object(typed) = value else {
        assert!(value.is_null(), "an untyped value");
        return Sql::Null;
    };
    let (class, inner) = typed.iter().next().expect("one storage class");
    match (class.as_str().unwrap(), inner) {
        ("integer", Value::Int(n)) => Sql::Integer(*n),
        ("real", Value::Int(n)) => Sql::Real(*n as f64),
        ("real", Value::Real(x)) => Sql::Real(*x),
        ("text", Value::String(s)) => Sql::Text(
            s.to_string_lossy()
                .replace("$FIXTURE", &fixture.to_string_lossy()),
        ),
        other => panic!("unknown stored value {other:?}"),
    }
}

/// The processes a case names, and the real lock probe, counted.
pub struct Fake {
    pub processes: Vec<(u64, Life)>,
    pub probed: Cell<bool>,
}

impl Probes for Fake {
    fn linux(&self) -> bool {
        true
    }
    fn life(&self, pid: u64) -> Option<Life> {
        self.processes
            .iter()
            .find(|(p, _)| *p == pid)
            .map(|(_, l)| *l)
    }
    fn reaches(&self, _pid: i32) -> bool {
        panic!("Linux reads /proc, never kill")
    }
    fn lock_free(&self, lock_file: &Path) -> bool {
        self.probed.set(true);
        System.lock_free(lock_file)
    }
}

/// Holds or releases the lock database as `lock` says; the held connection is returned.
pub fn lock(lock_file: &Path, lock: &str) -> Option<Connection> {
    if lock == "none" {
        return None;
    }
    fs::create_dir_all(lock_file.parent().unwrap()).unwrap();
    let conn = Connection::open(lock_file).unwrap();
    conn.query_row("PRAGMA locking_mode = EXCLUSIVE", [], |_| Ok(()))
        .unwrap();
    conn.execute_batch("BEGIN EXCLUSIVE").unwrap();
    if lock == "held" {
        return Some(conn);
    }
    conn.execute_batch("ROLLBACK").unwrap();
    conn.close().unwrap();
    None
}

pub fn write_mark(path: PathBuf, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

pub fn suffixed(lock_file: &Path, suffix: &str) -> PathBuf {
    let mut path = lock_file.as_os_str().to_owned();
    path.push(suffix);
    PathBuf::from(path)
}
