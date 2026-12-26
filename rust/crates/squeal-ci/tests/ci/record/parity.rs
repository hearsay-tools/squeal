//! Feed each stage the same upstream artifact, then repeat with the Rust part.
use super::*;
use squeal_ci::{
    codec::read_bundle,
    transfer::{ImportOptions, ScratchStore, import_results},
};
use squeal_json::{Value, parse, to_string};
mod project;
fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

fn isolated(name: &str) -> bool {
    if std::env::var_os("SQUEAL_CI_PARITY_CHILD").is_some() {
        return true;
    }
    let run = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("ci::record::parity::{name}"),
            "--nocapture",
        ])
        .env("SQUEAL_CI_PARITY_CHILD", "1")
        .env("CI", "true")
        .env("SQUEAL_TEST_SETTLED_MS", "-Infinity")
        .env("SQUEAL_TEST_NOW_MS", "1740000000000")
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains("1 passed"));
    false
}

fn checkout(tmp: &Path, vitest: bool) -> (PathBuf, Vec<String>) {
    let root = tmp.canonicalize().unwrap().join("checkout");
    fs::create_dir(&root).unwrap();
    git(&root, &["init", "-q"]);
    fs::write(
        root.join("package.json"),
        r#"{"name":"fixture","type":"module"}"#,
    )
    .unwrap();
    let command = if vitest {
        let module = repo().join("node_modules/vitest");
        fs::create_dir(root.join("node_modules")).unwrap();
        std::os::unix::fs::symlink(&module, root.join("node_modules/vitest")).unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        args(&[
            "node",
            module.join("vitest.mjs").to_str().unwrap(),
            "run",
            "a.test.mjs",
        ])
    } else {
        fs::write(root.join("squeal.config.json"), r#"{"nodeTest":[{"name":"js","include":["**/*.test.mjs"]}],"inputs":["extra/**"],"coverage":{"enabled":false}}"#).unwrap();
        args(&[
            "sh",
            "-c",
            r#"exec node --test --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr *.test.mjs"#,
        ])
    };
    (root, command)
}

fn oracle(root: &Path, op: &str, argv: &[String]) -> std::process::Output {
    let out = Command::new("node")
        .current_dir(root)
        .arg("--disable-warning=ExperimentalWarning")
        .arg(repo().join("plugins/claude-code/dist/cli/squeal.mjs"))
        .args(["ci", op])
        .args(argv)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    out
}

fn record(root: &Path, cmd: &[String]) -> [Value; 2] {
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "fixture"]);
    let exe = script(
        root.parent().unwrap(),
        &format!(
            "\"{}\" --exact ci::record::endpoint_entry --nocapture --quiet | sed -n '/^{{/p'",
            std::env::current_exe().unwrap().display()
        ),
    );
    ["../ts", "../rs"].map(|dir| {
        let mut a = args(&["--shard", "1/1", "--out", dir, "--"]);
        a.extend_from_slice(cmd);
        if dir == "../ts" {
            oracle(root, "record", &a);
        } else {
            let (code, _, err) = run_with_exe(&a, root, &exe);
            assert_eq!(code, 0, "{err}");
            assert!(err.contains("wrote 1 part"), "{err}");
        }
        let mut parts = read_parts_in(&[root.join(dir)]).unwrap();
        assert_eq!(parts.len(), 1);
        parts.remove(0).part
    })
}

fn exports(root: &Path, dir: &str, count: &str) -> [Value; 2] {
    let argv = args(&["--parts", dir, "--out", "../results.gz"]);
    let expected = oracle(root, "export", &argv);
    assert!(
        String::from_utf8_lossy(&expected.stdout).starts_with(count),
        "{expected:?}"
    );
    let read = || read_bundle(&fs::read(root.join("../results.gz")).unwrap()).unwrap();
    let ts = read();
    fs::remove_file(root.join("../results.gz")).unwrap();
    let (code, out, err) = export::run_cli(&argv, root);
    assert_eq!(code, 0, "{err}");
    assert_eq!(out.as_bytes(), expected.stdout);
    assert_eq!(err.as_bytes(), expected.stderr);
    [ts, read()]
}

fn names(rows: &Value) -> String {
    to_string(&Value::Array(
        rows.as_array()
            .unwrap()
            .iter()
            .map(|r| r["fullName"].clone())
            .collect(),
    ))
}

fn stored(bundle: &Value) -> Vec<String> {
    let store = ScratchStore::new().unwrap();
    let opts = ImportOptions {
        import_id: "id",
        file_hash: "h",
        now: 10,
        dry_run: false,
    };
    let counts = import_results(&store, bundle, opts, None).unwrap();
    assert_eq!(counts.results, 4);
    store
        .connection()
        .prepare(SQL)
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}
const SQL: &str = "SELECT full_name AS test_name FROM checks JOIN results ON checks.id=results.check_id ORDER BY full_name";
fn ts_stored(root: &Path, bundle: &Value) -> Value {
    let tmp = tempfile::tempdir_in(root.parent().unwrap()).unwrap();
    fs::write(tmp.path().join("bundle.json"), to_string(bundle)).unwrap();
    let output = Command::new("node")
        .current_dir(repo())
        .args([
            "--import",
            "tsx",
            "--input-type=module",
            "-e",
            r#"
import {readFileSync} from 'node:fs';
import {openStore} from './src/core/store/open.ts';
import {connectionOf} from './src/core/store/store.ts';
import {importResults} from './src/core/store/transfer-import.ts';
const [dir, sql] = process.argv.slice(1);
const store = openStore(dir);
try {
    const bundle = JSON.parse(readFileSync(dir+'/bundle.json','utf8'));
    importResults(store,bundle,{importId:'id',fileHash:'h',now:10});
    console.log(JSON.stringify(connectionOf(store).all(sql).map(r=>r.test_name)));
} finally { store.close(); }
"#,
        ])
        .arg(tmp.path())
        .arg(SQL)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    parse(std::str::from_utf8(&output.stdout).unwrap()).unwrap()
}

#[test]
fn surrogate_identities() {
    if !repo().join("node_modules/tsx").exists() || !isolated("surrogate_identities") {
        return;
    }
    for runner in ["vitest", "node:test"] {
        let tmp = tempfile::tempdir().unwrap();
        let (root, cmd) = checkout(tmp.path(), runner == "vitest");
        let tests = r#"test('z\ud800',()=>{});test('a\ud801',()=>{});test('normal',()=>{});"#;
        fs::write(
            root.join("a.test.mjs"),
            format!("import {{test}} from '{runner}'; {tests}"),
        )
        .unwrap();
        let [ts, rs] = record(&root, &cmd);
        let checks = |part: &Value| names(&part["testFiles"][0]["checks"]);
        assert_eq!(checks(&ts), r#"["z\ud800","a\ud801","normal"]"#);
        for dir in ["../ts", "../rs"] {
            let [expected, actual] = exports(&root, dir, "Exported 1 test file, 4 results");
            let rows = ts_stored(&root, &expected);
            assert_eq!(
                rows,
                squeal_json::array!["", "a\u{fffd}", "normal", "z\u{fffd}"]
            );
            assert_eq!(
                names(&expected["results"]),
                r#"[null,"a\ud801","normal","z\ud800"]"#
            );
            assert_eq!(checks(&rs), checks(&ts), "{runner}");
            assert_eq!(names(&actual["results"]), names(&expected["results"]));
            assert_eq!(Value::from(stored(&expected)), rows);
            assert_eq!(Value::from(stored(&actual)), rows);
            assert_eq!(to_string(&actual), to_string(&expected));
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn raw_paths_keep_endpoints() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    if !isolated("raw_paths_keep_endpoints") {
        return;
    }
    for literal in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let (root, cmd) = checkout(tmp.path(), false);
        fs::write(root.join(OsStr::from_bytes(b"raw-\xff")), "raw").unwrap();
        if literal {
            fs::write(root.join("raw-\u{fffd}"), "literal").unwrap();
        }
        fs::create_dir(root.join("extra")).unwrap();
        fs::write(root.join("extra/x"), "x").unwrap();
        for name in ["a.test.mjs", "b.test.mjs"] {
            fs::write(
                root.join(name),
                "import test from 'node:test'; test('green',()=>{}); test.skip('skip',()=>{});",
            )
            .unwrap();
        }
        let [ts, rs] = record(&root, &cmd);
        for dir in ["../ts", "../rs"] {
            let [expected, actual] = exports(&root, dir, "Exported 2 test files, 6 results");
            assert_eq!(to_string(&actual), to_string(&expected));
        }
        // Only TypeScript counts `.git` among the names in the checkout itself,
        // so only Rust finds them as in the commit; which has one name for two.
        let tops = |part: &Value| {
            let fields = part["stable"].as_object().unwrap().iter();
            let mut kept = squeal_json::Object::new();
            for (path, hash) in fields.filter(|(path, _)| path != &"./") {
                kept.insert(path.clone(), hash.clone());
            }
            (kept, part["stable"].get("./").is_some())
        };
        let ((ts_kept, ts_tops), (rs_kept, rs_tops)) = (tops(&ts), tops(&rs));
        assert_eq!(rs_kept, ts_kept);
        assert_eq!((ts_tops, rs_tops), (true, literal));
        for field in ["unstable", "touched", "evidence"] {
            assert!(ts.get(field).is_some());
            assert_eq!(rs[field], ts[field], "{field}");
        }
        let blobs = endpoints::committed_inputs(&root, "HEAD").unwrap();
        assert_eq!(
            blobs.get("raw-\u{fffd}").cloned(),
            literal.then(
                || squeal_ci::git_names::git(&root, &["rev-parse", "HEAD:raw-\u{fffd}"]).unwrap()
            )
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn raw_children_count_in_their_own_directory_only() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let tmp = tempfile::tempdir().unwrap();
    let (root, _) = checkout(tmp.path(), false);
    for (dir, file) in [
        (b"raw-\xff".as_slice(), "unrelated"),
        ("raw-\u{fffd}".as_bytes(), "literal"),
    ] {
        let parent = root.join(OsStr::from_bytes(dir));
        fs::create_dir(&parent).unwrap();
        fs::write(parent.join(file), "x").unwrap();
    }
    git(&root, &["add", "."]);
    git(&root, &["commit", "-qm", "fixture"]);
    let blobs = endpoints::committed_inputs(&root, "HEAD").unwrap();
    assert_eq!(
        blobs["raw-\u{fffd}/"],
        squeal_keys::files::names_hash(&["literal"])
    );
    assert_eq!(
        blobs["./"],
        squeal_keys::files::names_hash(&[
            "package.json",
            "squeal.config.json",
            "raw-\u{fffd}",
            "raw-\u{fffd}"
        ])
    );
}

#[test]
fn computed_folder_inputs() {
    if !isolated("computed_folder_inputs") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let (root, cmd) = checkout(tmp.path(), false);
    fs::create_dir_all(root.join("box/nested")).unwrap();
    fs::write(root.join("box/package.json"), r#"{"main":"nested/box.js"}"#).unwrap();
    fs::write(root.join("box/nested/box.js"), "module.exports = 1;").unwrap();
    fs::write(
        root.join("a.test.mjs"),
        r#"import test from 'node:test';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
test('box', () => { if (require(['.', 'box'].join('/')) !== 1) throw Error('wrong main'); });"#,
    )
    .unwrap();
    let [ts, rs] = record(&root, &cmd);
    let file = &ts["testFiles"][0];
    assert!(to_string(file).contains("box/package.json"), "{file:?}");
    assert_eq!(rs["testFiles"][0]["observed"], file["observed"]);
}

#[test]
fn absent_folder_candidates_are_evidence_not_missing_reads() {
    if !isolated("absent_folder_candidates_are_evidence_not_missing_reads") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let (root, cmd) = checkout(tmp.path(), false);
    fs::create_dir(root.join("lib")).unwrap();
    fs::write(root.join("lib/index.js"), "export const value = 1;").unwrap();
    fs::write(
        root.join("a.test.mjs"),
        r#"import test from 'node:test';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
test('index', () => { if (require('./lib').value !== 1) throw Error('wrong entry'); });"#,
    )
    .unwrap();
    fs::write(
        root.join("plain.test.mjs"),
        "import test from 'node:test'; test('plain',()=>{});",
    )
    .unwrap();
    let [ts, rs] = record(&root, &cmd);
    for part in [&ts, &rs] {
        for path in ["lib.js", "lib.json", "lib.node", "lib/package.json"] {
            assert_eq!(part["evidence"].get(path), Some(&Value::Null), "{path}");
        }
    }
    // An older part with no evidence of absence still proves only the plain test.
    let mut old = rs.as_object().unwrap().clone();
    let mut evidence = squeal_json::Object::new();
    for (path, value) in rs["evidence"].as_object().unwrap().iter() {
        if !value.is_null() {
            evidence.insert(path.clone(), value.clone());
        }
    }
    old.insert("evidence", evidence);
    squeal_ci::parts::write_part(&root.join("../old"), &old.into()).unwrap();
    exports(&root, "../old", "Exported 1 test file, 2 results");
    for dir in ["../ts", "../rs"] {
        exports(&root, dir, "Exported 2 test files, 4 results");
    }
    let select = |base: &str| {
        let argv = args(&[
            "--base",
            base,
            "--export",
            "../results.gz",
            "--runner",
            "node-test",
        ]);
        let (code, out, err) = squeal_ci::select::run_cli(&argv, &root);
        assert_eq!(code, 0, "{err}");
        parse(&out).unwrap()["projects"][0].clone()
    };
    assert_eq!(
        select("HEAD")["kept"],
        squeal_json::array!["a.test.mjs", "plain.test.mjs"]
    );
    fs::write(root.join("lib.js"), "export const value = 2;").unwrap();
    git(&root, &["add", "lib.js"]);
    git(&root, &["commit", "-qm", "shadow the folder"]);
    let changed = select("HEAD~");
    assert_eq!(changed["kept"], squeal_json::array!["plain.test.mjs"]);
    assert_eq!(changed["selected"][0]["path"], "a.test.mjs");
}
