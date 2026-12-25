//! 032-583. The other tests get results, and a file that the setting leaves
//! out is named as one that Squeal does not run.
use super::Repo;
use squeal_json::Value;
use std::fs;

const ALL: &str = r#"{"coverage":{"enabled":false}}"#;
const WITHOUT: &str = r#"{"coverage":{"enabled":false},"vitest":{"exclude":["lib.test.mjs"]}}"#;

#[test]
#[ignore = "requires pnpm install"]
fn a_file_the_setting_leaves_out_has_no_verdict_and_the_others_have() {
    let r = Repo::new();
    super::readers::readers_with(&r, 1, 0, WITHOUT);
    let edit = |file: &str| {
        let path = r.root.join(file);
        let text = fs::read_to_string(&path).unwrap();
        fs::write(path, text + "// edited\n").unwrap();
    };
    edit("d0.test.mjs");
    edit("lib.test.mjs");
    let v = r.status(&["--wait=60000", "d0.test.mjs", "lib.test.mjs"], 3);
    let sel = &v["selection"];
    assert_eq!(sel["reason"], "not-run", "{sel}");
    assert_eq!(sel["paths"][0]["kind"], "test-file");
    assert_eq!(sel["paths"][1]["kind"], "not-run");
    assert_eq!(sel["testFiles"].as_array().unwrap().len(), 1);
    assert_eq!(sel["testFiles"][0]["verdict"], "pass", "{sel}");
    assert_eq!(sel["testFiles"][0]["state"], "current", "{sel}");
    // Without the setting it is a test file again.
    fs::write(r.root.join("squeal.config.json"), ALL).unwrap();
    let v = r.status(&["--wait=60000", "lib.test.mjs"], 0);
    assert_eq!(v["selection"]["paths"][0]["kind"], "test-file", "{v}");
    // Excluding it does not touch the result of the other one.
    fs::write(r.root.join("squeal.config.json"), WITHOUT).unwrap();
    let v = r.status(&["--wait=60000", "lib.test.mjs"], 3);
    assert_eq!(v["selection"]["reason"], "not-run", "{v}");
    r.status(&["--wait=60000", "d0.test.mjs"], 0);
}

/// 032-587. The setting leaves out every test file: an empty list is an
/// answer too. The wait says so at once and does not wait for a list.
#[test]
#[ignore = "requires pnpm install"]
fn a_setting_that_leaves_every_file_out_is_named_at_once() {
    const NONE: &str = r#"{"coverage":{"enabled":false},"vitest":{"exclude":["*.test.mjs"]}}"#;
    let r = Repo::new();
    super::readers::readers_with(&r, 1, 0, ALL);
    let named = ["--wait=60000", "d0.test.mjs", "lib.test.mjs"];
    r.status(&named, 0);
    let not_run = || {
        let v = r.status(&named, 3);
        let sel = &v["selection"];
        assert_eq!(sel["reason"], "not-run", "{sel}");
        assert_eq!(sel["outcome"], "unmatched", "{sel}");
        assert_eq!(sel["complete"], Value::Bool(true), "{sel}");
        for p in sel["paths"].as_array().unwrap() {
            assert_eq!(p["kind"], "not-run", "{sel}");
        }
        let text = r.run(&[&["status"][..], &named].concat(), 3);
        assert!(text.contains("the daemon listed no test files"), "{text}");
    };
    fs::write(r.root.join("squeal.config.json"), NONE).unwrap();
    not_run();
    // The same from a daemon that never listed anything else.
    r.stop();
    r.run(&["start"], 0);
    not_run();
    fs::write(r.root.join("squeal.config.json"), ALL).unwrap();
    r.status(&named, 0);
}
