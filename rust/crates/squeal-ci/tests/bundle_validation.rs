#[path = "support/import_bundle.rs"]
mod fixture;

use squeal_ci::{
    codec::parse_bundle,
    transfer::{ImportOptions, Rekeying, ScratchStore, import_at, import_results},
};
use squeal_json::{Value, array, object, parse, to_string};

fn options(dry_run: bool) -> ImportOptions<'static> {
    ImportOptions {
        import_id: "i",
        file_hash: "h",
        now: 1,
        dry_run,
    }
}

fn rejected(bundle: &Value, message: &str) {
    let unchanged = to_string(bundle);
    for dry_run in [false, true] {
        let store = ScratchStore::new().unwrap();
        let changes = store.connection().total_changes();
        assert_eq!(
            import_results(&store, bundle, options(dry_run), None)
                .unwrap_err()
                .to_string(),
            message
        );
        assert_eq!(store.connection().total_changes(), changes);
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("absent/store.sqlite");
        let here = Rekeying::new("w", root.path(), None);
        assert_eq!(
            import_at(&path, bundle, options(dry_run), &here)
                .unwrap_err()
                .to_string(),
            message
        );
        assert!(!path.parent().unwrap().exists());
        assert_eq!(to_string(bundle), unchanged);
    }
}

#[test]
fn imports_keep_owned_parser_errors_and_reject_before_store_access() {
    let good = fixture::bundle(2, 3);
    let mut cases = vec![
        (Value::Null, "not a Squeal results export".to_owned()),
        (array![], "not a Squeal results export".to_owned()),
    ];
    for (path, value, message) in [
        (
            vec!["format"],
            "future".into(),
            "unknown format future; this Squeal reads squeal-results/1",
        ),
        (
            vec!["format"],
            Value::Null,
            "unknown format none; this Squeal reads squeal-results/1",
        ),
        (
            vec!["header", "createdAt"],
            "1".into(),
            "its header is malformed",
        ),
        (
            vec!["environments"],
            array![object! {}],
            "its environments are malformed",
        ),
        (
            vec!["testFiles"],
            array![object! {}],
            "its testFiles are malformed",
        ),
        (
            vec!["observedStartup"],
            array![object! {"project"=>"unit", "paths"=>array![1]}],
            "its observedStartup are malformed",
        ),
        (
            vec!["results"],
            array![object! {}],
            "its results are malformed",
        ),
        (
            vec!["projectDiscovery"],
            object! {"unit"=>false},
            "its projectDiscovery is malformed",
        ),
    ] {
        let mut bundle = good.clone();
        fixture::set(&mut bundle, &path, value);
        // A structural error must still precede carry and key-format errors.
        fixture::set(&mut bundle, &["header", "carry"], true.into());
        fixture::set(&mut bundle, &["header", "keyFormat"], 20.into());
        cases.push((bundle, message.to_owned()));
    }
    for (bundle, message) in cases {
        assert_eq!(parse_bundle(bundle.clone()).unwrap_err(), message);
        rejected(&bundle, &message);
    }
}

#[test]
fn import_constraints_still_follow_structural_validation() {
    let mut bundle = fixture::bundle(2, 3);
    fixture::set(&mut bundle, &["header", "keyFormat"], 20.into());
    rejected(
        &bundle,
        "the export's key format is 20; this Squeal's is 21",
    );
    fixture::set(&mut bundle, &["header", "carry"], true.into());
    rejected(
        &bundle,
        "it is a carry export (ci export --carry or --select), a pull request's partial results; squeal import takes no carry export, and has no option to",
    );
}

#[test]
fn owned_parser_preserves_metadata_and_import_leaves_input_unchanged() {
    let mut bundle = fixture::bundle(2, 3);
    fixture::set(
        &mut bundle,
        &["projectDiscovery"],
        object! {"unit"=>array!["test/*.ts"]},
    );
    fixture::set(
        &mut bundle,
        &["environments"],
        array![object! {
            "project"=>"unit", "hash"=>"e", "descriptor"=>object!{"extra"=>array![1, false]},
            "testPatterns"=>object!{"cwd"=>".", "include"=>array!["test/*.ts"],
                "exclude"=>array![], "dot"=>true, "unsupported"=>false}
        }],
    );
    fixture::set(
        &mut bundle,
        &["extra"],
        parse(r#"{"surrogate":"\ud800","order":[null,1,false]}"#).unwrap(),
    );
    fixture::set(
        &mut bundle,
        &["header", "source"],
        object! {"kind"=>"github", "runId"=>42},
    );
    let encoded = to_string(&bundle);
    assert_eq!(to_string(&parse_bundle(bundle.clone()).unwrap()), encoded);
    for dry_run in [true, false] {
        let store = ScratchStore::new().unwrap();
        let counts = import_results(&store, &bundle, options(dry_run), None).unwrap();
        assert_eq!((counts.results, counts.closures), (36, 2));
        let results: i64 = store
            .connection()
            .query_row("SELECT count(*) FROM results", [], |r| r.get(0))
            .unwrap();
        assert_eq!(results, if dry_run { 0 } else { 36 });
        assert_eq!(to_string(&bundle), encoded);
    }
}
