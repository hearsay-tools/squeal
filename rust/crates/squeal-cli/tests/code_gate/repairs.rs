use super::Repo;
use std::path::Path;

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
        let sleep = if name == "a" {
            "await new Promise(r=>setTimeout(r,500));"
        } else {
            ""
        };
        r.put(
            &format!("{name}.test.cjs"),
            &format!("require('node:test')('ok',async()=>{{{sleep} require('./x.cjs')()}})"),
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
    r.put("x.cjs", "module.exports=()=>3");
    let v = r.json(ARGS, 0);
    assert_eq!(v["runs"][0]["selected"][0], "x.test.cjs");
    assert_eq!(v["runs"][0]["selected"][1], "z.test.cjs");
    assert_eq!(v["scope"]["narrowed"], 1);
}
