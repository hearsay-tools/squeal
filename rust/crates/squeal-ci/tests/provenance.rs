//! Export proof and its cost on one shared import (018 D2, 032-719).
use squeal_ci::transfer::{ImportOptions, ScratchStore, export_results, import_results};
use squeal_json::{Value, array, object, to_string};
use squeal_keys::{digest::sha256_text, environment::KEY_FORMAT_VERSION};
use std::time::Instant;

fn header(whole: bool) -> Value {
    object! {"squealVersion"=>"0.2.0-beta.253","keyFormat"=>KEY_FORMAT_VERSION,"commit"=>Value::Null,
    "dirty"=>false,"createdAt"=>1,"wholeSets"=>whole,"source"=>object!{"kind"=>"local"}}
}

fn imported(n: usize, paths: usize, cases: usize) -> ScratchStore {
    let paths = (0..paths)
        .map(|i| format!("src/module{i}.ts"))
        .collect::<Vec<_>>();
    let mut files = vec![];
    let mut results = vec![];
    for i in 0..n {
        let path = format!("test/{i}.test.ts");
        let key = format!("key{i}");
        files.push(object! {"project"=>"unit","path"=>&path,"key"=>&key,"observed"=>object!{},
            "closure"=>object!{"paths"=>paths.clone(),"complete"=>true,"method"=>"static imports plus declared inputs"}});
        for j in 0..=cases {
            let name = (j < cases).then(|| format!("case{j}"));
            results.push(object! {"project"=>"unit","testPath"=>&path,"key"=>&key,
            "kind"=>if name.is_some() {"test"} else {"file"},"fullName"=>name,
            "location"=>Value::Null,"durationMs"=>1,"outcome"=>"pass"});
        }
    }
    let bundle = object! {"format"=>"squeal-results/1","header"=>header(true),"environments"=>array![],
    "testFiles"=>files,"observedStartup"=>array![],"results"=>results};
    let store = ScratchStore::new().unwrap();
    let options = ImportOptions {
        import_id: "i",
        file_hash: "h",
        now: 1,
        dry_run: false,
    };
    assert_eq!(
        import_results(&store, &bundle, options, None)
            .unwrap()
            .results,
        n * (cases + 1)
    );
    store
        .connection()
        .execute(
            "INSERT INTO test_file_keys SELECT 'w',project,path,key,1,NULL FROM import_files",
            [],
        )
        .unwrap();
    store
}

/// Time only public export, not fixture construction, JSON encoding or drop.
/// cargo test --locked --release -p squeal-ci --test provenance -- --ignored --nocapture
#[test]
#[ignore]
fn measure_export() {
    for (n, paths) in [(1, 10), (100, 100), (2550, 100), (2550, 1300)] {
        let store = imported(n, paths, 17);
        for mode in ["whole", "compat", "untrusted"] {
            if mode == "untrusted" {
                store
                    .connection()
                    .execute("UPDATE imports SET header='{}'", [])
                    .unwrap();
            }
            let h = header(mode != "compat");
            let start = Instant::now();
            let e = export_results(&store, "w", &h).unwrap();
            let us = start.elapsed().as_micros();
            let accepted = if mode == "untrusted" { 0 } else { n };
            assert_eq!(e.bundle["testFiles"].as_array().unwrap().len(), accepted);
            assert_eq!(e.bundle["results"].as_array().unwrap().len(), accepted * 18);
            println!(
                "{n},{paths},{mode},{us},{}",
                sha256_text(&to_string(&e.bundle))
            );
        }
    }
}

#[test]
fn shared_header_never_proves_another_placement_or_import() {
    let store = imported(7, 1, 1);
    let db = store.connection();
    db.execute_batch(
        "UPDATE import_files SET key='other' WHERE key='key1';
         UPDATE import_files SET project='other' WHERE key='key2';
         UPDATE import_files SET path='other' WHERE key='key3';
         UPDATE import_files SET import_id='other' WHERE key IN ('key4','key5');
         INSERT INTO imports VALUES ('other','{}','h',1);
         UPDATE results SET run_id='import:other' WHERE key='key5';",
    )
    .unwrap();
    let export = || export_results(&store, "w", &header(true)).unwrap();
    let e = export();
    assert_eq!(e.counts["noResult"].as_i64(), Some(5));
    assert_eq!(e.bundle["testFiles"][0]["key"], "key0");
    assert_eq!(e.bundle["testFiles"][1]["key"], "key6");
    db.execute("UPDATE imports SET header='{' WHERE id='i'", [])
        .unwrap();
    assert_eq!(export().counts["noResult"].as_i64(), Some(7));
}

#[test]
fn untrusted_or_missing_import_is_not_proof() {
    let store = imported(2, 1, 1);
    let db = store.connection();
    let check = || {
        let e = export_results(&store, "w", &header(true)).unwrap();
        assert_eq!(e.counts["noResult"].as_i64(), Some(2));
        assert_eq!(e.bundle["results"], array![]);
        let compat = export_results(&store, "w", &header(false)).unwrap();
        assert_eq!(compat.counts["results"].as_i64(), Some(4));
    };
    for h in [
        "{",
        r#"{"keyFormat":20,"wholeSets":true}"#,
        r#"{"keyFormat":21}"#,
        r#"{"keyFormat":21,"wholeSets":"true"}"#,
    ] {
        db.execute("UPDATE imports SET header=?", [h]).unwrap();
        check();
    }
    db.execute("DELETE FROM imports", []).unwrap();
    check();
    db.execute_batch("DROP TABLE imports; DROP TABLE import_files")
        .unwrap();
    check();
}

#[test]
fn partial_mixed_and_missing_runs_are_not_exported() {
    let store = imported(6, 1, 2);
    store.connection().execute_batch(
        "DELETE FROM results WHERE key='key0' AND check_id IN (SELECT id FROM checks WHERE kind='file');
         DELETE FROM results WHERE key='key1' AND check_id IN (SELECT id FROM checks WHERE kind='test');
         UPDATE results SET run_id='other' WHERE key='key2' AND check_id IN (SELECT id FROM checks WHERE full_name='case0');
         UPDATE results SET run_id='missing' WHERE key='key3';
         UPDATE results SET outcome='fail' WHERE key='key4';
         UPDATE test_file_keys SET pending='running' WHERE key='key5';",
    ).unwrap();
    let e = export_results(&store, "w", &header(true)).unwrap();
    assert_eq!(
        e.counts,
        object! {"keyed"=>5,"testFiles"=>0,"results"=>0,"noKey"=>1,"noResult"=>4,"failed"=>1,"absolute"=>0}
    );
}

#[test]
fn local_run_uses_recorded_order_but_exports_the_same_bytes_as_compat() {
    let store = imported(1, 1, 2);
    let db = store.connection();
    let digest = squeal_store::result_set::digest(
        "key0",
        [
            ("test", Some("case0"), "pass"),
            ("test", Some("case1"), "pass"),
            ("file", None, "pass"),
        ],
    );
    let files = array![object! {"project"=>"unit","path"=>"test/0.test.ts","sets"=>array![digest]}];
    db.execute(
        "INSERT INTO runs VALUES ('local','w',1,?,NULL,'log',1,2,'pass')",
        [to_string(&files)],
    )
    .unwrap();
    db.execute("UPDATE results SET run_id='local'", []).unwrap();
    let export = || export_results(&store, "w", &header(true)).unwrap();
    let e = export();
    assert_eq!(e.bundle["results"][0]["kind"], "file");
    let compat = export_results(&store, "w", &header(false)).unwrap();
    assert_eq!(
        to_string(&e.bundle),
        to_string(&compat.bundle).replace("\"wholeSets\":false", "\"wholeSets\":true")
    );
    db.execute(
        "DELETE FROM results WHERE rowid=(SELECT min(rowid) FROM results)",
        [],
    )
    .unwrap();
    assert_eq!(export().counts["noResult"].as_i64(), Some(1));
}
