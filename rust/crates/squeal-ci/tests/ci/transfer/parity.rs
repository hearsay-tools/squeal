//! Compare real SQLite rows, not just the number of keys reproduced.
use super::*;
use crate::ci::select::kit::set;
use squeal_ci::{
    codec::{gzip, read_bundle},
    transfer::{ImportCounts, export_results},
};
use squeal_json::parse;
use squeal_store::repos::TestFileRef;
use std::{fs, path::Path, process::Command};

const ORACLE: &str = r#"
import {readFileSync,writeFileSync} from 'node:fs';
import {openStore} from './src/core/store/open.ts';
import {recordWorktreeEnvironments} from './src/core/store/environments.ts';
import {connectionOf} from './src/core/store/store.ts';
import {decodeBundle,encodeBundle} from './src/core/store/transfer-bundle.ts';
import {importResults} from './src/core/store/transfer-import.ts';
import {rekeyingHere} from './src/core/store/transfer-lists.ts';
import {rekeyFiles} from './src/core/store/transfer-rekey.ts';
import {exportResults} from './src/core/store/transfer.ts';
const [dir,mode,local,blobs,queries]=process.argv.slice(1);
const store=openStore(dir);
try {
  const b=decodeBundle(readFileSync(dir+'/rust.gz'));
  if(typeof b==='string') throw Error(b);
  const conn=connectionOf(store);
  if(mode!=='environment') recordWorktreeEnvironments(store,'w',[{hash:'here',descriptor:JSON.parse(local)}],1);
  const closure=mode==='unlisted'?()=>undefined:mode==='list'?()=>[]:undefined;
  const rekeying=rekeyingHere(store,'w',mode==='commit'?null:new Map(JSON.parse(blobs)),['extra/**'],closure);
  const run=()=>importResults(store,b,{importId:'imp',fileHash:'h',now:10,rekeying});
  const first=run(), second=run();
  const [outcome]=rekeyFiles(store,b,rekeying).values();
  const rows=JSON.parse(queries).map(q=>conn.all(q).map(r=>Object.values(r)));
  store.testFileKeys.upsertMany([{worktreeId:'w',testFile:b.testFiles[0],key:outcome.key??b.testFiles[0].key,revision:1,pending:null}]);
  const result=exportResults(store,'w',b.header);
  writeFileSync(dir+'/ts.gz',encodeBundle(result.bundle));
  console.log(JSON.stringify({first,second,rows,counts:result.counts,refused:outcome.refused??null}));
} finally { store.close(); }
"#;
const QUERIES: [&str; 10] = [
    // TypeScript does not know the mark of 032-1270.
    "SELECT id,json_remove(header,'$.gitSaid'),file_hash,imported_at FROM imports ORDER BY id",
    "SELECT * FROM import_files ORDER BY path",
    "SELECT * FROM import_exported_files ORDER BY path",
    "SELECT * FROM import_rekeys ORDER BY path",
    "SELECT * FROM test_files ORDER BY path",
    "SELECT * FROM meta WHERE key LIKE 'observed%' ORDER BY key",
    "SELECT * FROM environments ORDER BY hash",
    "SELECT * FROM checks ORDER BY id",
    "SELECT * FROM results ORDER BY check_id",
    "SELECT * FROM worktree_environment_hashes ORDER BY project",
];
fn inspect(store: &ScratchStore, statement: &str) -> Value {
    let mut q = store.connection().prepare(statement).unwrap();
    let n = q.column_count();
    let rows = q
        .query_map([], |r| {
            use rusqlite::types::ValueRef::*;
            let mut row = vec![];
            for i in 0..n {
                row.push(match r.get_ref(i)? {
                    Null => Value::Null,
                    Integer(x) => x.into(),
                    Real(x) => x.into(),
                    Text(s) => std::str::from_utf8(s).unwrap().into(),
                    Blob(_) => panic!("unexpected blob"),
                })
            }
            Ok(Value::Array(row))
        })
        .unwrap();
    Value::Array(rows.collect::<rusqlite::Result<_>>().unwrap())
}
fn counts(c: ImportCounts) -> Value {
    object! {"results"=>c.results as i64,"alreadyStored"=>c.already_stored as i64,"closures"=>c.closures as i64,
    "observed"=>c.observed as i64,"startup"=>c.startup as i64,"rekeyed"=>c.rekeyed as i64}
}
fn fixture(commit: &str, blobs: &HashMap<String, String>, mode: &str) -> Value {
    let paths = ["data/", "src/a.ts", FILE];
    let exported = key("ci", &paths, blobs, None);
    let mut b = bundle(
        commit,
        &paths,
        if mode == "unproven" {
            "other"
        } else {
            &exported
        },
    );
    let mut f = b["testFiles"][0].clone();
    set(
        &mut f,
        "observed",
        object! {"observed"=>array!["data/"],"observedDirect"=>array!["src/a.ts"],"observedModules"=>array!["src/a.ts"]},
    );
    set(&mut b, "testFiles", array![f]);
    set(
        &mut b,
        "observedStartup",
        array![object! {"project"=>"unit","paths"=>array!["pre.js","pre.js"]}],
    );
    let mut test = b["results"][0].clone();
    let mut file = test.clone();
    let location = if mode == "location" {
        parse(r#"{"path":"s\ud800","line":1,"column":2}"#).unwrap()
    } else {
        object! {"path"=>FILE,"line"=>3,"column"=>9}
    };
    set(&mut test, "location", location);
    set(&mut test, "outcome", "skip");
    set(&mut file, "kind", "file");
    set(&mut file, "fullName", Value::Null);
    set(&mut b, "results", array![test, file]);
    b
}

#[test]
fn surrogate_location_matches_typescript() {
    compare(&["location"]);
}

#[test]
fn import_rekey_refusals_and_bidirectional_gzip_match_typescript() {
    compare(&[
        "ok",
        "unproven",
        "commit",
        "list",
        "unlisted",
        "environment",
    ]);
}

fn compare(modes: &[&str]) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap();
    if !repo.join("node_modules/tsx").exists() {
        return;
    }
    let r = Repo::new(&[
        (FILE, "test"),
        ("data/a/b", "value"),
        ("src/a.ts", "source"),
        ("extra/input", "more"),
    ]);
    let blobs = committed_inputs(&r.root, &r.base).unwrap();
    let entries = blobs
        .iter()
        .filter(|(p, _)| !p.ends_with('/'))
        .map(|(p, h)| array![p, h])
        .collect::<Vec<_>>();
    for &mode in modes {
        let tmp = tempfile::tempdir().unwrap();
        let b = fixture(&r.base, &blobs, mode);
        fs::write(tmp.path().join("rust.gz"), gzip(to_string(&b).as_bytes())).unwrap();
        let output = Command::new("node")
            .current_dir(&repo)
            .args(["--import", "tsx", "--input-type=module", "-e", ORACLE])
            .arg(tmp.path())
            .arg(mode)
            .arg(to_string(&descriptor(true)))
            .arg(to_string(&entries.clone().into()))
            .arg(to_string(&QUERIES.to_vec().into()))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let expected = parse(&String::from_utf8(output.stdout).unwrap()).unwrap();
        let s = if mode == "environment" {
            ScratchStore::new().unwrap()
        } else {
            store()
        };
        let mut here = Rekeying::new("w", &r.root, (mode != "commit").then_some(&blobs));
        let mut lists = HashMap::new();
        if mode == "list" {
            lists.insert(TestFileRef::new("unit", FILE), vec![]);
        }
        if matches!(mode, "list" | "unlisted") {
            here.closures = Some(&lists);
        }
        let inputs = array!["extra/**"];
        here.inputs = Some(&inputs);
        for step in ["first", "second"] {
            let c = import_results(&s, &b, options(), Some(&here)).unwrap();
            assert_eq!(
                to_string(&counts(c)),
                to_string(&expected[step]),
                "{mode} {step}"
            );
        }
        assert_eq!(
            expected["refused"],
            Value::from((!matches!(mode, "ok" | "location")).then_some(mode))
        );
        for (i, q) in QUERIES.iter().enumerate() {
            assert_eq!(
                to_string(&inspect(&s, q)),
                to_string(&expected["rows"][i]),
                "{mode} {q}"
            );
        }
        if mode == "location" {
            assert_eq!(
                inspect(
                    &s,
                    "SELECT location_path FROM results WHERE location_line=1"
                ),
                array![array!["s\u{fffd}"]]
            );
        }
        s.connection()
            .execute(
                "INSERT INTO main.test_file_keys SELECT 'w',project,path,key,1,NULL FROM import_files",
                [],
            )
            .unwrap();
        let result = export_results(&s, "w", &b["header"]).unwrap();
        let oracle = read_bundle(&fs::read(tmp.path().join("ts.gz")).unwrap()).unwrap();
        assert_eq!(to_string(&result.bundle), to_string(&oracle), "{mode}");
        assert_eq!(result.counts, expected["counts"]);
    }
}
