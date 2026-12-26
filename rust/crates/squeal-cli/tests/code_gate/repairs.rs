use super::Repo;
use std::{fs, path::Path};

fn gate(direct: bool) -> Repo {
    let r = Repo::new();
    r.put("x.cjs", "module.exports=()=>1");
    r.put("wrapper.cjs", "module.exports=require('./x.cjs')");
    r.put(
        "direct.test.cjs",
        "require('node:test')('ok',()=>require('node:assert').equal(require('./x.cjs')(),2))",
    );
    let src = if direct { "x" } else { "wrapper" };
    r.put("other.test.cjs",&format!("require('node:test')('bad',()=>{{console.error('failure marker');require('node:assert').equal(require('./{src}.cjs')(),1)}})"));
    r.commit();
    r.put("x.cjs", "module.exports=()=>2");
    r
}
const ARGS: &[&str] = &["code", "--base", "HEAD", "--narrow"];
#[test]
fn direct_fallback_still_fills_tier_with_transitive_importer() {
    let v = gate(false).json(ARGS, 3);
    assert_eq!(v["verdict"], "incomplete");
    assert_eq!(v["functions"][0]["gap"], "test-failed");
    assert_eq!(
        v["functions"][0]["loaders"]["measured"][0],
        "direct.test.cjs"
    );
    assert_eq!(
        v["functions"][0]["loaders"]["measured"][1],
        "other.test.cjs"
    );
    assert_eq!(v["runs"][0]["completed"].as_array().unwrap().len(), 2);
    assert_eq!(v["runs"][0]["failed"][0]["path"], "other.test.cjs");
}
#[test]
fn shortest_other_direct_importer_beats_path_order() {
    let r = Repo::new();
    r.put(
        "squeal.config.json",
        r#"{"runner":{"tierSize":1},"nodeTest":[{"name":"node","include":["*.test.cjs"]}]}"#,
    );
    r.put("x.cjs", "module.exports=()=>1");
    for name in ["x", "a", "z"] {
        r.put(
            &format!("{name}.test.cjs"),
            "require('node:test')('ok',()=>{require('./x.cjs')()})",
        );
    }
    r.commit();
    r.put("x.cjs", "module.exports=()=>2");
    let writer = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/claude-code/dist/cli/squeal.mjs");
    let out = r
        .command("node")
        .arg(writer)
        .args(["code", "--base", "HEAD", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    // The recorded times decide the order. How long these files took on a
    // loaded machine says nothing.
    let store = rusqlite::Connection::open(r.root().join(".git/squeal/store.sqlite")).unwrap();
    for (name, ms) in [("x", 700), ("a", 900), ("z", 800)] {
        let changed = store
            .execute(
                "UPDATE results SET duration_ms=?1 WHERE check_id IN
                 (SELECT id FROM checks WHERE test_path=?2)",
                (ms, format!("{name}.test.cjs")),
            )
            .unwrap();
        assert!(changed > 0, "no result of {name}");
    }
    drop(store);
    r.put("x.cjs", "module.exports=()=>3");
    let v = r.json(ARGS, 0);
    assert_eq!(v["runs"][0]["selected"][0], "x.test.cjs");
    assert_eq!(v["runs"][0]["selected"][1], "z.test.cjs");
    assert_eq!(v["scope"]["narrowed"], 1);
    let estimate = &v["runs"][0]["estimate"];
    assert_eq!(estimate["files"], 2);
    assert_eq!(estimate["known"], 2);
    assert_eq!(estimate["width"], 1);
    assert!(estimate["seconds"].as_i64().unwrap() >= 1);
}
#[test]
fn keeps_failure_output_and_reports_estimate() {
    let r = gate(true);
    let v = r.json(ARGS, 3);
    let run = &v["runs"][0];
    assert_eq!(run["estimate"]["files"], 2);
    assert_eq!(run["estimate"]["known"], 0);
    assert_eq!(run["estimate"]["width"], 4);
    assert!(run["estimate"]["seconds"].is_null());
    let path = Path::new(run["log"].as_str().unwrap());
    assert!(path.is_dir());
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o700);
    assert!(!r.root().join(".git/squeal/store.sqlite").exists());
    assert!(
        fs::read_dir(path.join("node-test/node"))
            .unwrap()
            .any(|entry| {
                fs::read_to_string(entry.unwrap().path())
                    .is_ok_and(|s| s.contains("failure marker"))
            })
    );
}

#[test]
fn never_follows_a_linked_runs_directory() {
    let r = gate(true);
    let store = r.root().join(".git/squeal");
    let other = r.root().join("../other");
    fs::create_dir(&store).unwrap();
    fs::create_dir(&other).unwrap();
    std::os::unix::fs::symlink(&other, store.join("runs")).unwrap();
    let v = r.json(ARGS, 3);
    assert!(v["runs"][0].get("log").is_none());
    assert_eq!(v["functions"][0]["gap"], "test-failed");
    assert_eq!(fs::read_dir(other).unwrap().count(), 0);
}

#[test]
fn keeps_failure_output_in_existing_0775_ts_store_and_runs_without_mutating_sqlite() {
    use std::os::unix::fs::PermissionsExt;
    let r = Repo::new();
    r.put("x.cjs", "module.exports=()=>1");
    r.put(
        "x.test.cjs",
        "require('node:test')('ok',()=>{console.error('warm failure marker');require('node:assert').equal(require('./x.cjs')(),2)})",
    );
    r.commit();
    r.put("x.cjs", "module.exports=()=>2");
    let writer = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/claude-code/dist/cli/squeal.mjs");
    let seed = r
        .command("node")
        .arg(writer)
        .args(["code", "--base", "HEAD", "--narrow", "--json"])
        .output()
        .unwrap();
    assert!(seed.status.success(), "{seed:?}");
    let store = r.root().join(".git/squeal");
    let runs = store.join("runs");
    fs::create_dir_all(&runs).unwrap();
    fs::set_permissions(&store, fs::Permissions::from_mode(0o775)).unwrap();
    fs::set_permissions(&runs, fs::Permissions::from_mode(0o775)).unwrap();
    let main_before = fs::read(store.join("store.sqlite")).unwrap();
    let code_before = fs::read(store.join("code.sqlite")).unwrap();
    r.put("x.cjs", "module.exports=()=>3");
    let v = r.json(ARGS, 3);
    let path = Path::new(v["runs"][0]["log"].as_str().unwrap());
    assert!(path.is_dir());
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(
        store.metadata().unwrap().permissions().mode() & 0o777,
        0o775
    );
    assert_eq!(runs.metadata().unwrap().permissions().mode() & 0o777, 0o775);
    assert!(
        fs::read_dir(path.join("node-test/node"))
            .unwrap()
            .any(|entry| {
                fs::read_to_string(entry.unwrap().path())
                    .is_ok_and(|s| s.contains("warm failure marker"))
            })
    );
    assert_eq!(fs::read(store.join("store.sqlite")).unwrap(), main_before);
    assert_eq!(fs::read(store.join("code.sqlite")).unwrap(), code_before);
}
