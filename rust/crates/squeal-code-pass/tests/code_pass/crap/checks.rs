use super::*;

mod rollback;

// Snapshot the committed WAL too. The TS and Rust steps each see the same
// pre-switch store, and the oracle returns raw meta strings, not parsed JSON.
fn ts_all_off(db: &Store) -> Option<String> {
    let copy = db.path().with_file_name("pre-switch.sqlite");
    db.connection()
        .execute("VACUUM INTO ?", [copy.to_str().unwrap()])
        .unwrap();
    let script = r#"
        import { DatabaseSync } from 'node:sqlite';
        import { Connection } from './src/core/store/connection.ts';
        import { createCodeStore } from './src/core/code/store/store.ts';
        import { runCoverageStep } from './src/core/code/crap/step.ts';
        const path = process.argv[1];
        const store = createCodeStore(new Connection(new DatabaseSync(path)), 1, path);
        runCoverageStep({store, worktreeId:'w', revision:2, now:()=>2, threshold:7,
            checks:{measures:[], exclude:[], excluded:()=>false, children:false}});
        console.log(store.meta.get('coverage:w'));
        console.log(store.meta.get('coverageChange:w'));
        store.close();
    "#;
    tsx(script, &copy)
}

fn judged(db: &Store, crap: bool, uncovered: bool, hit: i64) -> Step<'static> {
    let file = count_source(&mut Pass::new("w", ObjectFormat::Sha1), db, "a.ts", TEXT);
    db.put_parts(
        "k",
        4,
        &CoverageRecord {
            sources: vec![source(&file.blob, hit)],
            unread: vec![],
        },
        1,
    )
    .unwrap();
    let mut step = Step::new("w", 1, 1, 3.);
    step.crap = crap;
    step.uncovered = uncovered;
    load(&mut step, &["a.ts"], &[("z.ts", "k")]);
    assert_eq!(step.run(db).unwrap().judged, 1);
    assert!(db.meta("coverage:w:a.ts").unwrap().is_some());
    assert!(db.meta("coverageChange:w").unwrap().is_none());
    step.crap = false;
    step.uncovered = false;
    step.revision = 2;
    step.at = 2;
    step.threshold = 7.;
    step
}

#[test]
fn all_off_retains_summary_and_notifies_once() {
    for (crap, uncovered, off) in [
        (true, true, r#"["crap","uncovered"]"#),
        (true, false, r#"["crap"]"#),
        (false, true, r#"["uncovered"]"#),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let db = Store::create_scratch(dir.path()).unwrap();
        let mut step = judged(&db, crap, uncovered, 1);
        let oracle = ts_all_off(&db);
        let report = step.run(&db).unwrap();
        assert_eq!(
            (report.judged, report.transitions, report.counting),
            (0, 0, false)
        );
        let states = db.states("w", "a.ts").unwrap();
        assert_eq!(states.len(), 1);
        assert_eq!(states[0].measure, Measure::Complexity);
        assert!(db.meta("coverage:w:a.ts").unwrap().is_none());
        let summary = db.meta("coverage:w").unwrap().unwrap();
        let notice = db.meta("coverageChange:w").unwrap().unwrap();
        assert_eq!(
            summary,
            r#"{"v":1,"since":1,"provider":4,"files":{},"threshold":3,"checks":[]}"#
        );
        assert_eq!(
            notice,
            format!(r#"{{"revision":2,"at":2,"off":{off},"excluded":0}}"#)
        );
        if let Some(raw) = oracle {
            assert_eq!(format!("{summary}\n{notice}\n"), raw);
        }

        let writes = db.connection().total_changes();
        for rev in 3..=4 {
            step.revision = rev;
            step.at = rev * 10;
            assert_eq!(step.run(&db).unwrap().judged, 0);
        }
        assert_eq!(db.connection().total_changes(), writes);

        // The first observation on re-enable is a failure, not a recovery
        // or a new function. It must not notify for either measure.
        db.put_parts(
            "k",
            4,
            &CoverageRecord {
                sources: vec![source(&states[0].blob, 0)],
                unread: vec![],
            },
            5,
        )
        .unwrap();
        step.revision = 5;
        step.at = 50;
        step.threshold = 3.;
        step.crap = true;
        step.uncovered = true;
        let report = step.run(&db).unwrap();
        assert_eq!((report.judged, report.transitions), (1, 0));
        let after = db.states("w", "a.ts").unwrap();
        assert_eq!(after.len(), 3);
        assert!(after[1..].iter().all(|s| s.outcome == Outcome::Fail));
        assert!(db.history("w", &states[0].check).unwrap().is_empty());
        assert_eq!(db.meta("coverageChange:w").unwrap().unwrap(), notice);
        assert!(db.meta("coverage:w:a.ts").unwrap().is_some());
        assert!(
            !db.meta("coverage:w")
                .unwrap()
                .unwrap()
                .contains("\"checks\"")
        );
    }
}

#[test]
fn idle_before_first_judgment_creates_no_summary_or_notice() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let mut step = Step::new("w", 1, 1, 3.);
    step.crap = false;
    step.uncovered = false;
    step.run(&db).unwrap();
    assert!(db.meta("coverage:w").unwrap().is_none());
    assert!(db.meta("coverageChange:w").unwrap().is_none());
}

#[test]
fn all_off_keeps_prior_policy_and_only_unrelated_waiting_paths() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let step = judged(&db, true, false, 1);
    db.set_meta(
        "coverage:w",
        Some(concat!(
            r#"{"v":1,"since":1,"provider":4,"files":{"a.ts":{}},"quiet":["a.ts"],"#,
            r#""withoutImports":2,"threshold":3,"brought":{"a.ts":1,"b.ts":1},"#,
            r#""checks":["crap"],"exclude":["gen/**"],"children":true}"#,
        )),
    )
    .unwrap();
    let oracle = ts_all_off(&db);
    step.run(&db).unwrap();
    let summary = db.meta("coverage:w").unwrap().unwrap();
    assert_eq!(
        summary,
        concat!(
            r#"{"v":1,"since":1,"provider":4,"files":{},"withoutImports":2,"threshold":3,"#,
            r#""exclude":["gen/**"],"children":true,"checks":[],"brought":{"b.ts":1}}"#,
        )
    );
    if let Some(raw) = oracle {
        let notice = db.meta("coverageChange:w").unwrap().unwrap();
        assert_eq!(format!("{summary}\n{notice}\n"), raw);
    }
}

#[test]
fn large_pending_summary_keeps_loaders_and_removes_only_stale_paths() {
    use squeal_json::{JsString, Object, Value, object, parse, to_string};

    let dir = tempfile::tempdir().unwrap();
    let db = Store::create_scratch(dir.path()).unwrap();
    let count = count_file(TEXT, Language::Typescript, None);
    db.put_count(&count, 1).unwrap();
    let mut files = Object::new();
    let mut brought = Object::new();
    for i in 0..64 {
        let path = i.to_string();
        db.put_file(
            "w",
            &CodeFile {
                path: path.clone(),
                blob: count.blob.clone(),
                language: "typescript".into(),
                counter_version: count.counter_version,
                size: TEXT.len() as i64,
                revision: 1,
                too_big: false,
            },
        )
        .unwrap();
        files.insert(&path, object! {"loaders" => &path});
        brought.insert(&path, i64::from(i));
    }
    files.insert("gone", Value::Null);
    files.insert(JsString::from_utf16(vec![0xd800]), Value::Null);
    let prior = object! {
        "v" => 1_i64, "since" => 1_i64, "provider" => COVERAGE_RECORD_VERSION,
        "files" => files, "brought" => brought.clone(), "quiet" => vec!["2", "10"]
    };
    db.set_meta("coverage:w", Some(&to_string(&prior))).unwrap();
    for path in ["gone", "�", "2"] {
        db.set_meta(&format!("coverage:w:{path}"), Some("kept"))
            .unwrap();
    }
    let mut step = Step::new("w", 2, 2, 3.);
    step.listed = false;
    step.run(&db).unwrap();
    let text = db.meta("coverage:w").unwrap().unwrap();
    let current = parse(&text).unwrap();
    assert_eq!(current["brought"], Value::Object(brought));
    assert_eq!(current["quiet"], squeal_json::array!["10", "2"]);
    assert_eq!(current["files"]["2"]["loaders"], "2");
    assert!(!text.contains("gone"));
    assert!(!text.contains(r"\ud800"));
    assert_eq!(db.meta("coverage:w:gone").unwrap(), None);
    for key in ["coverage:w:�", "coverage:w:2"] {
        assert_eq!(db.meta(key).unwrap().as_deref(), Some("kept"));
    }
    step.run(&db).unwrap();
    assert_eq!(db.meta("coverage:w").unwrap().unwrap(), text);
}
