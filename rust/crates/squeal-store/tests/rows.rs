//! Spec 032 D5: `schema.sql` and `rows.jsonl` loaded into fresh databases, read back read-only
//! and dumped, give `rows.jsonl` byte for byte: typed storage classes, raw-deflate and JSON
//! decoding, and `JSON.stringify`'s text.

mod common;

use std::collections::BTreeSet;

use common::{TempDir, contract, kind_of, load_section, schema_sections};
use rusqlite::Connection;
use squeal_store::{StoreKind, decode, dump, read};

#[test]
fn rows_round_trip_byte_identical() {
    let dir = TempDir::new("rows");
    let rows = contract("store/rows.jsonl");
    let mut dumped = Vec::new();
    for section in schema_sections(&contract("store/schema.sql")) {
        let path = dir.path().join(&section.name);
        load_section(&section, &rows, &path).close().unwrap();
        dumped.extend(read(&path, kind_of(&section.name), dump::rows).unwrap());
    }
    let expected: Vec<&str> = rows.lines().filter(|line| !line.is_empty()).collect();
    for (i, (line, want)) in dumped.iter().zip(&expected).enumerate() {
        assert_eq!(line, want, "rows.jsonl line {}", i + 1);
    }
    assert_eq!(dumped.len(), expected.len(), "rows dumped");
}

#[test]
fn schema_sections_hold_the_three_stores() {
    let names: Vec<String> = schema_sections(&contract("store/schema.sql"))
        .into_iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(names, ["store.sqlite", "code.sqlite", "lint.sqlite"]);
}

/// Spec 032 D5: every table the reader names exists in `schema.sql`, and every table there is
/// named, versioned or lazy, so a table added by a later contract change fails here.
#[test]
fn every_named_table_and_encoded_column_exists() {
    for section in schema_sections(&contract("store/schema.sql")) {
        let kind = kind_of(&section.name);
        let conn = Connection::open_in_memory().unwrap();
        for entry in &section.tables {
            conn.execute_batch(entry).unwrap();
        }
        // SQLite's own tables (`sqlite_sequence`) are no store's.
        let own =
            "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT GLOB 'sqlite_*'";
        let tables: BTreeSet<String> = conn
            .prepare(own)
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let named: BTreeSet<String> = kind
            .versioned_tables()
            .iter()
            .chain(kind.lazy_tables())
            .map(|t| (*t).to_owned())
            .collect();
        assert_eq!(tables, named, "{}", section.name);
        for (store, table, column, _) in decode::ENCODED {
            if *store != kind {
                continue;
            }
            let found: i64 = conn
                .query_row(
                    "SELECT count(*) FROM pragma_table_info(?1) WHERE name = ?2",
                    [table, column],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(found, 1, "{}/{table}.{column}", section.name);
        }
    }
    assert_eq!(StoreKind::ALL.len(), 3);
}
