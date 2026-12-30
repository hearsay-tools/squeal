mod cancel;
mod repairs;
use super::proof::Repo;

#[test]
fn reads_threshold_at_merge_base() {
    let r = Repo::new();
    r.put(
        "squeal.config.json",
        r#"{"complexity":{"threshold":1},"coverage":{"exclude":["x.js"]}}"#,
    );
    r.commit();
    r.put("squeal.config.json", "{}");
    r.put("x.js", "function f(x) { return x ? 1 : 0; }");
    let v = r.json(&["code", "--base=HEAD", "x.js"], 1);
    assert_eq!(v["format"], "squeal-code-gate/1");
    assert_eq!(v["verdict"], "violations");
    let file = |value: i64| {
        let f = &v["functions"][0];
        let e = squeal_json::object! {
            "path"=>"x.js", "qualifiedName"=>f["qualifiedName"].clone(), "bodyHash"=>f["bodyHash"].clone(),
            "baseCommit"=>v["base"]["commit"].clone(), "measure"=>"complexity", "kind"=>"approved",
            "value"=>value, "approver"=>"reviewer", "issue"=>"https://example.org/1"
        };
        let exceptions =
            squeal_json::object! {"format"=>"squeal-code-exceptions/1", "entries"=>vec![e]};
        r.put("exceptions.json", &squeal_json::to_string(&exceptions));
    };
    let args = [
        "code",
        "--base=HEAD",
        "x.js",
        "--exceptions",
        "exceptions.json",
    ];
    file(2);
    assert_eq!(r.json(&args, 0)["functions"][0]["state"], "accepted");
    file(1);
    assert_eq!(
        r.json(&args, 1)["functions"][0]["exceptions"][0]["outcome"],
        "over-value"
    );
    r.put("x.js", "function f(x) { return x ? 2 : 0; }");
    assert_eq!(
        r.json(&args, 1)["exceptions"]["unused"][0]["why"],
        "body-hash"
    );
}
#[test]
fn measures_uncached_node_test_and_reports_missing_loader() {
    let r = Repo::new();
    r.put("x.cjs", "exports.f=()=>1");
    r.put(
        "x.test.cjs",
        // 032-601: a node:test file gives way to the person's own work.
        "if(require('node:os').getPriority()<10)throw Error('nice');require('node:test')('value',()=>require('node:assert').equal(require('./x.cjs').f(),2))",
    );
    r.commit();
    r.put("x.cjs", "exports.f=()=>2");
    let v = r.json(
        &[
            "code",
            "--base",
            "HEAD",
            "--narrow",
            "--group",
            "tests",
            "--test",
            "x.test.cjs",
            "--rerun-stored-failures",
        ],
        0,
    );
    assert_eq!(v["runs"][0]["completed"][0], "x.test.cjs");
    assert_eq!(v["runs"][0]["estimate"]["files"], 1);
    assert!(v["runs"][0].get("log").is_none());
    assert_eq!(v["functions"][0]["state"], "pass");
    assert_eq!(v["functions"][0]["coverage"]["share"], 1);
    let v = r.json(&["code", "--base=HEAD", "--timeout=1"], 3);
    assert_eq!(v["budget"]["timedOut"].as_bool(), Some(true));
    r.put("other.js", "function missed() {return 1}");
    let v = r.json(&["code", "--base", "HEAD", "other.js"], 3);
    assert_eq!(v["functions"][0]["gap"], "no-loader");
    let text = r.run(&["code", "--base=HEAD", "other.js"], 3);
    assert!(text.contains("no test Squeal runs loads its file"));
}
#[test]
fn validates_parts_exceptions_and_usage_before_collecting() {
    let r = Repo::new();
    r.commit();
    for (flag, value) in [
        ("--parts", "missing"),
        ("--exceptions", "squeal.config.json"),
        ("--group", "missing"),
        ("--timeout", "0"),
        ("--changed", ""),
    ] {
        assert!(
            r.run(&["code", "--base", "HEAD", flag, value], 2)
                .contains("squeal code:")
        );
    }
    r.put(
        "part.json",
        r#"{"format":"squeal-ci-part/6","header":{},"projects":[],"testFiles":[],"evidence":{}}"#,
    );
    r.put(
        "except.json",
        r#"{"format":"squeal-code-exceptions/1","entries":[]}"#,
    );
    let v = r.json(
        &[
            "code",
            "--base",
            "HEAD",
            "--parts",
            "part.json",
            "--exceptions",
            "except.json",
        ],
        0,
    );
    assert_eq!(v["exceptions"]["unused"].as_array().unwrap().len(), 0);
}

#[test]
fn reuses_a_real_stored_node_result_and_its_coverage() {
    let r = Repo::new();
    r.put("x.cjs", "exports.f=()=>1");
    r.put(
        "x.test.cjs",
        "require('node:test')('value',()=>require('node:assert').equal(require('./x.cjs').f(),2))",
    );
    r.commit();
    r.put("x.cjs", "exports.f=()=>2");
    // The shipping writer seeds both stores in this disposable git repo.
    let args = ["code", "--base", "HEAD", "--json"];
    let writer = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/claude-code/dist/cli/squeal.mjs");
    let out = r.command("node").arg(writer).args(args).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let v = r.json(&args[..3], 0);
    assert!(v["runs"][0].get("estimate").is_none());
    assert_eq!(
        v["runs"][0]["from"]["x.test.cjs"],
        "store",
        "{} {out:?}",
        squeal_json::to_string(&v)
    );
    assert_eq!(v["functions"][0]["coverage"]["share"], 1);
    r.put("x.cjs", "exports.f=()=>3");
    let out = r
        .command("node")
        .arg(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../plugins/claude-code/dist/cli/squeal.mjs"),
        )
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let v = r.json(&["code", "--base=HEAD", "--rerun-stored-failures"], 3);
    assert_eq!(
        v["runs"][0]["storedRerun"]["x.test.cjs"]["outcome"],
        "failed"
    );
}

#[cfg(unix)]
#[test]
fn vitest_certifies_part_then_runs_after_source_changes() {
    let modules = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules");
    if !modules.join("vitest").exists() {
        return;
    }
    let r = Repo::new();
    std::fs::create_dir(r.root().join("src")).unwrap();
    std::fs::create_dir(r.root().join("test")).unwrap();
    r.put(".gitignore", "node_modules\n");
    r.put("squeal.config.json", "{}");
    r.put(
        "package.json",
        r#"{"type":"module","devDependencies":{"vitest":"*"}}"#,
    );
    r.put("src/x.js", "export function f(){return 1}");
    r.put("test/x.test.js", "import {test, expect} from 'vitest'; import {f} from '../src/x.js'; test('value',()=>expect(f()).toBeGreaterThan(0))");
    r.commit();
    r.put("src/x.js", "export function f(){return 2}");
    std::fs::create_dir(r.root().join("node_modules")).unwrap();
    std::os::unix::fs::symlink(modules.join("vitest"), r.root().join("node_modules/vitest"))
        .unwrap();
    let writer = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../plugins/claude-code/dist/cli/squeal.mjs");
    let out = r
        .command("node")
        .arg(writer)
        .env("CI", "true")
        .args([
            "ci",
            "record",
            "--out",
            "../parts",
            "--",
            "node",
            "node_modules/vitest/vitest.mjs",
            "run",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    // A real part need not have read witnesses for Vite's transformed inputs. Model a
    // recorder that saw these two known fixture blobs so this case always tests reuse.
    let mut parts = squeal_ci::parts::read_parts_in(&[r.root().join("../parts")]).unwrap();
    let part = &mut parts.first_mut().unwrap().part;
    let mut evidence = part["evidence"].as_object().unwrap().clone();
    let format = squeal_ci::endpoints::object_format(&r.root()).unwrap();
    for path in ["src/x.js", "test/x.test.js"] {
        evidence.insert(
            path,
            squeal_ci::endpoints::here(&r.root(), path, format)
                .unwrap()
                .0
                .unwrap(),
        );
    }
    if let squeal_json::Value::Object(o) = part {
        o.insert("evidence", evidence);
    }
    r.put("part.json", &squeal_json::to_string(part));
    let args = ["code", "--base", "HEAD", "--parts", "part.json"];
    let v = r.json(&args, 0);
    assert!(v["runs"][0].get("estimate").is_none());
    assert_eq!(
        v["runs"][0]["from"]["test/x.test.js"],
        "parts",
        "{} {out:?}",
        squeal_json::to_string(&v)
    );
    r.put("src/x.js", "export function f(){return 3}");
    let v = r.json(&args, 0);
    assert_ne!(v["runs"][0]["from"]["test/x.test.js"], "parts");
    assert_eq!(
        v["runs"][0]["refused"]["test/x.test.js"]["input"],
        "src/x.js"
    );
    assert_eq!(v["functions"][0]["coverage"]["share"], 1);
}

#[test]
fn a_head_only_prepare_never_runs() {
    let r = Repo::new();
    r.put("x.test.cjs", "require('node:test')('test',()=>{})");
    r.commit();
    r.put("squeal.config.json",r#"{"nodeTest":[{"name":"node","include":["*.test.cjs"],"prepare":{"command":["node","-e","require('node:fs').writeFileSync('prepared','')"]}}]}"#);
    let args = ["code", "--base=HEAD", "--test=x.test.cjs"];
    let v = r.json(&args, 3);
    assert_eq!(v["runs"][0]["estimate"]["files"], 1);
    assert_eq!(v["runs"][0]["prepare"][0]["outcome"], "not-at-base");
    assert!(!r.root().join("prepared").exists());
    r.commit();
    let v = r.json(&args, 0);
    assert_eq!(v["runs"][0]["prepare"][0]["outcome"], "passed");
    assert!(r.root().join("prepared").exists());
}
