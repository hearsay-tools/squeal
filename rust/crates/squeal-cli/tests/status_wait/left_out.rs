//! 032-583. The other tests get results, and a file that the setting leaves
//! out is named as one that Squeal does not run.
use super::Repo;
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
