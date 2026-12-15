use rusqlite::Connection;
use squeal_code::{CodeReads, Collation, ReportOptions, read_code_report};
use squeal_code_pass::{
    count::{Language, count_file},
    store::*,
};
use squeal_policy::ComplexityPolicy;
use squeal_store::{
    StoreKind, read,
    repos::{Consumer, ShellSession},
};

#[test]
fn exact_contract_and_refuse_existing_store() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    assert!(Store::create_scratch(dir.path()).is_err());
    let contract = include_str!("../../../../../test/contracts/store/schema.sql")
        .split("-- database: code.sqlite")
        .nth(1)
        .unwrap()
        .split("-- database:")
        .next()
        .unwrap();
    let reference = Connection::open_in_memory().unwrap();
    reference.execute_batch(contract).unwrap();
    let schema = |c: &Connection| {
        c.prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY name")
            .unwrap()
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap()
    };
    assert_eq!(schema(db.connection()), schema(&reference));
    for (key, n) in [
        ("user_version", 1),
        ("auto_vacuum", 2),
        ("page_size", 4096),
        ("busy_timeout", 1000),
        ("synchronous", 1),
        ("journal_size_limit", 67108864),
        ("cache_size", -16384),
        ("temp_store", 2),
    ] {
        assert_eq!(
            db.connection()
                .pragma_query_value(None, key, |r| r.get::<_, i64>(0))
                .unwrap(),
            n,
            "{key}"
        );
    }
    assert_eq!(
        db.connection()
            .pragma_query_value(None, "journal_mode", |r| r.get::<_, String>(0))
            .unwrap(),
        "wal"
    );
}

#[test]
fn read_back_with_slice_one() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let count = count_file("function f(a){if(a) return a}", Language::Javascript, None);
    let file = CodeFile {
        path: "f.js".into(),
        blob: count.blob.clone(),
        language: "javascript".into(),
        counter_version: 6,
        size: 29,
        revision: 8,
        too_big: false,
    };
    db.put_file("w", &file).unwrap();
    assert_eq!(db.uncounted("w").unwrap(), std::slice::from_ref(&file));
    db.put_count(&count, 10).unwrap();
    assert!(db.uncounted("w").unwrap().is_empty());
    assert_eq!(db.count(&file).unwrap().unwrap(), count);
    let check = CodeCheck {
        path: file.path.clone(),
        qualified_name: "f".into(),
        occurrence: 0,
    };
    let state = CodeState {
        check: check.clone(),
        measure: Measure::Complexity,
        outcome: Outcome::Fail,
        value: Some(2.),
        threshold: Some(1.),
        counted_at: 8,
        changed_at: 7,
        blob: file.blob.clone(),
    };
    db.put_state("w", &state).unwrap();
    let consumer = Consumer {
        worktree_id: "w".into(),
        session_id: "s".into(),
        agent_id: "a".into(),
    };
    let view = ViewEntry {
        check,
        measure: state.measure,
        outcome: state.outcome,
        told: Told::Full,
    };
    db.put_view(&consumer, &view, state.threshold, 10).unwrap();
    let main = dir.path().join("store.sqlite");
    Connection::open(&main)
        .unwrap()
        .execute_batch("PRAGMA user_version=1")
        .unwrap();
    read(&main, StoreKind::Main, |main| {
        read(db.path(), StoreKind::Code, |snap| {
            let reads = CodeReads::new(snap);
            assert_eq!(reads.files("w")?, std::slice::from_ref(&file));
            assert_eq!(reads.states("w")?, std::slice::from_ref(&state));
            assert_eq!(reads.views(&consumer)?, std::slice::from_ref(&view));
            let stored = reads.count(&file)?.unwrap();
            assert_eq!(stored.functions, count.json()["functions"]);
            assert_eq!(stored.errors, count.json()["errors"]);
            let report = read_code_report(
                main,
                &reads,
                "w",
                &ComplexityPolicy {
                    enabled: true,
                    threshold: 1.,
                    max_file_bytes: 1024.,
                },
                &ReportOptions {
                    changed: false,
                    told: false,
                    shell: &ShellSession {
                        session: None,
                        agent: None,
                    },
                    collation: &Collation::new("en"),
                },
            )?;
            assert!(report.files.is_empty());
            assert_eq!(report.functions.len(), 1);
            let f = &report.functions[0];
            assert_eq!(f.check, state.check);
            assert_eq!(f.complexity, state.value);
            assert_eq!(f.decisions, stored.functions[0]["decisions"]);
            assert_eq!(f.changed_at, 7);
            Ok(())
        })
    })
    .unwrap();
}

#[test]
fn shared_parts_monotonic_time_prune_and_missing_sources() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut record = CoverageRecord {
        sources: ["ż.ts", "a.ts"]
            .map(|p| CoverageSource {
                path: p.into(),
                blob: "🦀".into(),
                lines: vec![0, 255, 1, 16],
                covered: vec![2],
                functions: vec![[1, 0, 2, 1, 0]],
            })
            .to_vec(),
        unread: vec!["other.ts".into()],
    };
    db.put_parts("a", 4, &record, 7).unwrap();
    db.put_parts("b", 4, &record, 8).unwrap();
    db.put_parts("b", 4, &record, 2).unwrap();
    assert_eq!(db.stored_at("b", 4).unwrap(), Some(9));
    let get = || CoverageRecord::decode(&db.coverage("b", 4).unwrap().unwrap()).unwrap();
    assert_eq!(get(), record);
    db.put_coverage("old", 3, &record.encode(), 100).unwrap();
    let prune = |keys: &[&str]| {
        db.prune(Prune {
            worktrees: &["w"],
            consumers: &[],
            result_keys: Some(keys),
            cutoff: 100,
        })
        .unwrap()
    };
    assert_eq!(
        prune(&["old", "b"]),
        Removed {
            coverage: 2,
            ..Default::default()
        }
    );
    db.connection()
        .execute("DELETE FROM coverage_parts WHERE id=1", [])
        .unwrap();
    record.unread.push(record.sources.remove(0).path);
    assert_eq!(get(), record);
    assert_eq!(
        prune(&[]),
        Removed {
            coverage: 1,
            parts: 1,
            ..Default::default()
        }
    );
}
