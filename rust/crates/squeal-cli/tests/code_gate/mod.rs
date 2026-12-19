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
}
#[test]
fn measures_uncached_node_test_and_reports_missing_loader() {
    let r = Repo::new();
    r.put("x.cjs", "exports.f=()=>1");
    r.put(
        "x.test.cjs",
        "require('node:test')('value',()=>require('node:assert').equal(require('./x.cjs').f(),2))",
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
    assert_eq!(v["functions"][0]["state"], "pass");
    assert_eq!(v["functions"][0]["coverage"]["share"], 1);
    r.put("other.js", "function missed() {return 1}");
    let v = r.json(&["code", "--base", "HEAD", "other.js"], 3);
    assert_eq!(v["functions"][0]["gap"], "no-loader");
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
