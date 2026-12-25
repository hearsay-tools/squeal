use super::*;
use squeal_json::object;
use squeal_keys::volatile::TempRoots;
use squeal_states::{
    FingerprintRules, ScratchFailures, Witness, known_failure, states::read_worktree_states,
};
use squeal_store::Snapshot;

fn rules() -> FingerprintRules {
    FingerprintRules {
        roots: TempRoots::new(&["/tmp"]),
        vt: VtPattern::Node24_21,
    }
}

#[test]
fn js_summary_survives_but_ambiguous_names_and_fingerprints_refuse() {
    for (from, to, ok) in [
        (r#""diff":null"#, r#""diff":"+ foo\ud800""#, true),
        ("case", r"case\ud800", false),
        ("oops", r"oops\ud800", false),
    ] {
        let (_tmp, _scratch, _guard, mut db, ext) = setup();
        let raw = to_string(&report(&[("case", "fail")]))
            .replace(from, to)
            .replace(
                r#""stack":null"#,
                r#""stack":"at src.js:3:9\nat x.js:11:4""#,
            );
        let b = batch(
            &mut db,
            ext.worktree(),
            "K",
            "js",
            Completion::Report(&parse(&raw).unwrap()),
        );
        results_fixture::apply(&mut db, &b);
        let seed = read(&mut db, &ext);
        if ok {
            let seed = seed.unwrap();
            let failure = &seed.known[0];
            assert_eq!(failure.summary.units().last(), Some(0xd800));
            assert_eq!(failure.frame.as_ref().unwrap().line, 11.);
        } else {
            assert!(seed.is_err(), "{from}");
        }
    }
}

#[test]
fn frame_requires_original_js_throw_not_its_sqlite_spelling() {
    let (_tmp, _scratch, _guard, mut db, ext) = setup();
    let wt = ext.worktree();
    let raw = to_string(&report(&[("case", "fail")]))
        .replace("src.js", "�.js")
        .replace(r#""stack":null"#, r#""stack":"at �.js:3:9\nat x.js:11:4""#);
    let b = batch(
        &mut db,
        wt,
        "K",
        "js",
        Completion::Report(&parse(&raw).unwrap()),
    );
    results_fixture::apply(&mut db, &b);
    let tx = db.transaction().unwrap();
    let id = tx
        .query_row("SELECT id FROM checks WHERE kind='test'", [], |r| r.get(0))
        .unwrap();
    let s = Snapshot::borrowed(&tx, StoreKind::Main);
    let rules = rules();
    let state = &read_worktree_states(&s, wt).unwrap().notable[0];
    let mut rows = ScratchFailures::new(&s, wt, &rules).unwrap();
    for (path, matches) in [(r#""�.js""#, true), (r#""\ud800.js""#, false)] {
        let mut out = known_failure(state, 1);
        out.insert(
            "location",
            object! {"path" => parse(path).unwrap(),"line"=>3,"column"=>9},
        );
        rows.attribute(
            id,
            state,
            Some(Witness {
                key: "K",
                run: "js",
                at: 25,
                remote: Some("builder"),
            }),
            &mut out,
        )
        .unwrap();
        assert_eq!(out.get("testFileFrame").is_some(), matches);
        assert_eq!(out.get("recorded").unwrap()["remote"], "builder");
    }
}

#[test]
fn charge_repeated_placement_before_copy_then_know_no_source_and_refuse_conflicts() {
    let (_tmp, _scratch, _guard, mut db, ext) = setup();
    db.execute_batch(
        r#"INSERT INTO meta VALUES('failed-run-remotes','{"own":{"p\u0000x.js":"runner"}}')"#,
    )
    .unwrap();
    let tx = db.transaction().unwrap();
    let id = tx
        .query_row("SELECT id FROM checks WHERE kind='test'", [], |r| r.get(0))
        .unwrap();
    let wt = ext.worktree();
    let rules = rules();
    let s = Snapshot::borrowed(&tx, StoreKind::Main);
    let state = &read_worktree_states(&s, wt).unwrap().notable[0];
    let probe = |rows: &mut ScratchFailures<'_>, name| {
        let mut out = known_failure(state, 1);
        rows.attribute(
            id,
            state,
            Some(Witness {
                key: "K",
                run: "own",
                at: 25,
                remote: Some(name),
            }),
            &mut out,
        )
        .map(|()| out.get("recordedUnknown").is_none())
    };
    {
        let mut rows = ScratchFailures::new(&s, wt, &rules).unwrap();
        assert!(probe(&mut rows, "runner").is_ok());
        assert!(probe(&mut rows, "different").is_err());
    }
    tx.execute("DELETE FROM meta WHERE key='failed-run-remotes'", [])
        .unwrap();
    let mut rows = ScratchFailures::new(&s, wt, &rules).unwrap();
    let name = "x".repeat(128 * 1024);
    for _ in 0..63 {
        assert!(probe(&mut rows, &name).unwrap());
    }
    assert!(!probe(&mut rows, &name).unwrap());
}

/// 032-665: 8 MiB of recorded errors refused every start beside 240 failures.
#[test]
fn a_start_beside_oversize_metadata_does_not_know_who_recorded_a_failure() {
    let (_tmp, _scratch, _guard, mut db, ext) = setup();
    for (size, known) in [(64 * 1024, true), (8 * 1024 * 1024, false)] {
        let value = to_string(&object! {"own"=>object! {"p\0x.js"=>"x".repeat(size)}});
        db.execute(
            "INSERT OR REPLACE INTO meta VALUES('failed-run-remotes',?)",
            [value],
        )
        .unwrap();
        let failure = &read(&mut db, &ext).unwrap().known[0];
        assert_eq!(failure.recorded.is_some(), known, "{size}");
        assert_eq!(failure.recorded_unknown, !known, "{size}");
    }
}
