//! A splice writes the bytes that a decode of the whole map would write.
use super::super::{
    sets::{Entries, Family},
    splice::Map,
};
use super::*;
use std::collections::BTreeSet;

const READS: Family = Family::Modules;

fn whole(raw: &str, adds: &[(&str, &str)]) -> String {
    let mut entries = READS.decode(raw).unwrap();
    add(&mut entries, adds);
    READS.encode(entries)
}
fn add(entries: &mut Entries, adds: &[(&str, &str)]) {
    for (name, path) in adds {
        let paths = entries.entry((*name).into()).or_default();
        paths.push((*path).into());
        squeal_keys::js::sort_utf16(paths);
        paths.dedup();
    }
}

#[test]
fn a_splice_equals_a_whole_rewrite() {
    let all = concat!(
        r#"{"b":["x","y,]\"}"],"d\"[":[],"f":["\\"],"😀":["1"],""#,
        "\u{e000}",
        r#"":["2"]}"#
    );
    let one = r#"{"m":["n"]}"#;
    let adds: [&[(&str, &str)]; 6] = [
        &[("b", "a"), ("f", "\\")],
        &[
            ("a", "1"),
            ("c", "2"),
            ("c1", "3"),
            ("z", "4"),
            ("\u{ffff}", "5"),
        ],
        &[("d\"[", "in"), ("e\\", "q\"")],
        &[("m", "n")],
        &[("😀", "2"), ("😁", "3")],
        &[("", "nameless")],
    ];
    for raw in [all, one, "{}"] {
        for adds in adds {
            let names: BTreeSet<_> = adds.iter().map(|(name, _)| *name).collect();
            let map = Map::read(READS, raw, names.iter().copied()).unwrap();
            let mut entries = map.decode(READS).unwrap();
            assert!(entries.len() <= names.len());
            add(&mut entries, adds);
            assert_eq!(
                map.encode(entries, &names),
                whole(raw, adds),
                "{raw} {adds:?}"
            );
        }
    }
}

#[test]
fn any_other_text_needs_the_whole_decode() {
    for raw in [
        "",
        "[]",
        "{",
        "{}x",
        "{,}",
        r#"{"a":["b"],}"#,
        r#"{"a":["b"]"#,
        r#"{"a":["b"}"#,
        r#"{"a":["b",]}"#,
        r#"{"a":[1]}"#,
        r#"{"a" :[]}"#,
        r#"{"a","b":[]}"#,
        r#"{"b":[],"a":[]}"#,
        r#"{"a":[],"a":[]}"#,
        r#"{"a":["\ud800"]}"#,
        r#"{"a":["b"]}}"#,
    ] {
        assert!(Map::read(READS, raw, ["a"].into_iter()).is_none(), "{raw}");
    }
    assert!(Map::read(Family::Globs, "{}", ["a"].into_iter()).is_none());
}

/// Two runs learn at the same time. The second to enter the writer reads what
/// the first one stored.
#[test]
fn two_merges_at_once_lose_no_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let open = || {
        let db = Connection::open(&path).unwrap();
        db.busy_timeout(std::time::Duration::from_secs(10)).unwrap();
        db
    };
    open()
        .execute_batch(
            r#"PRAGMA journal_mode=WAL; CREATE TABLE meta(key TEXT PRIMARY KEY,value TEXT);
            INSERT INTO meta VALUES ('observedModules.p','{"kept.js":["old"]}');"#,
        )
        .unwrap();
    std::thread::scope(|s| {
        for by in 0..2 {
            s.spawn(move || {
                let mut db = open();
                for i in 0..50 {
                    let row = object! {
                        "testFile" => object! { "project" => "p", "path" => format!("t{}.js", i % 7) },
                        "modules" => array![format!("{by}-{i}")]
                    };
                    let delta = Delta::new(Some(&object! { "observed" => array![row] }), vec![]);
                    let tx = db
                        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                        .unwrap();
                    delta.unwrap().merge(&tx).unwrap();
                    tx.commit().unwrap();
                }
            });
        }
    });
    let raw: String = open()
        .query_row(
            "SELECT value FROM meta WHERE key='observedModules.p'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let entries = READS.decode(&raw).unwrap();
    assert_eq!(entries["kept.js"], ["old"]);
    for i in 0..50 {
        for by in 0..2 {
            assert!(entries[&format!("t{}.js", i % 7)].contains(&format!("{by}-{i}")));
        }
    }
}
