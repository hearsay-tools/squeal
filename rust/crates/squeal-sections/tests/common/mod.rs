//! The golden files of `test/contracts/status-sections/` and their stores (row 032-14).

#![allow(dead_code)] // Each test file uses its own share of these helpers.

#[path = "../../../squeal-store/tests/common/mod.rs"]
mod store_common;

use std::path::PathBuf;

use squeal_json::Value;
use squeal_store::StoreKind;
pub use store_common::TempDir;

/// One golden line: the section's kind, the case's name, its input and TypeScript's output.
pub struct Golden {
    pub kind: String,
    pub name: String,
    pub input: Value,
    pub output: Value,
}

/// The cases of `<group>.jsonl`; panics on a kind its header does not list, or on a kind
/// outside `known`, the kinds this crate's test of the group reproduces.
pub fn golden(group: &str, known: &[&str]) -> Vec<Golden> {
    let text = store_common::contract(&format!("status-sections/{group}.jsonl"));
    let mut lines = text.lines();
    let header = squeal_json::parse(lines.next().expect("a header line")).unwrap();
    assert_eq!(header.get("group").and_then(Value::as_str), Some(group));
    let listed: Vec<&str> = header
        .get("kinds")
        .and_then(Value::as_array)
        .expect("the header's kinds")
        .iter()
        .map(|kind| kind.as_str().expect("a kind"))
        .collect();
    for kind in &listed {
        assert!(
            known.contains(kind),
            "{group}.jsonl lists kind {kind:?}, which this test does not reproduce"
        );
    }
    lines
        .map(|line| {
            let value = squeal_json::parse(line).unwrap_or_else(|e| panic!("{line}: {e}"));
            let text = |key: &str| value.get(key).and_then(Value::as_str).unwrap().to_owned();
            let kind = text("kind");
            assert!(
                listed.contains(&kind.as_str()),
                "{group}.jsonl: unknown kind {kind:?}"
            );
            Golden {
                name: text("name"),
                input: value.get("input").cloned().unwrap(),
                output: value.get("output").cloned().unwrap(),
                kind,
            }
        })
        .collect()
}

impl Golden {
    /// `kind/name`, for messages.
    pub fn id(&self) -> String {
        format!("{}/{}", self.kind, self.name)
    }

    /// The input's string member `key`.
    pub fn text(&self, key: &str) -> String {
        self.input
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("{}: input {key}", self.id()))
            .to_owned()
    }

    /// Fails unless `actual` writes the same JSON as TypeScript's output.
    pub fn check(&self, actual: &Value) {
        let want = squeal_json::to_string(&self.output);
        let got = squeal_json::to_string(actual);
        assert_eq!(got, want, "{}: Rust differs from TypeScript", self.id());
    }
}

/// A new store of `kind` at `path`, with the contract's tables and no rows.
pub fn empty(kind: StoreKind, path: &std::path::Path) -> rusqlite::Connection {
    store_common::load_section(&store_common::section(kind), "", path)
}

/// The three stores of a case, loaded from its `stores` input into a temporary directory.
pub struct Stores {
    _dir: TempDir,
    pub main: PathBuf,
    pub code: PathBuf,
    pub lint: PathBuf,
}

/// Loads `input.stores`: `store.sqlite` and, when present, `code.sqlite` and `lint.sqlite`, each
/// from its dumped rows, or as a file at its `userVersion` (`empty`: no tables).
pub fn stores(case: &Golden) -> Stores {
    let dir = TempDir::new("sections");
    let path = |kind: StoreKind| dir.path().join(kind.file_name());
    let dumped = case.input.get("stores").expect("input.stores");
    for kind in StoreKind::ALL {
        let Some(side) = dumped.get(kind.file_name()) else {
            continue;
        };
        if side.is_null() {
            continue;
        }
        let file = path(kind);
        match side {
            Value::Array(rows) => {
                let text: Vec<String> = rows.iter().map(squeal_json::to_string).collect();
                store_common::load_section(&store_common::section(kind), &text.join("\n"), &file)
                    .close()
                    .unwrap();
            }
            Value::Object(_) => {
                let version = side.get("userVersion").and_then(Value::as_i64).unwrap();
                if side.get("empty").and_then(Value::as_bool) == Some(true) {
                    std::fs::write(&file, b"").unwrap();
                } else {
                    let conn = rusqlite::Connection::open(&file).unwrap();
                    conn.execute_batch(&format!(
                        "PRAGMA user_version = {version}; CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);"
                    ))
                    .unwrap();
                    conn.close().unwrap();
                }
            }
            other => panic!("{}: stores.{}: {other:?}", case.id(), kind.file_name()),
        }
    }
    Stores {
        main: path(StoreKind::Main),
        code: path(StoreKind::Code),
        lint: path(StoreKind::Lint),
        _dir: dir,
    }
}
