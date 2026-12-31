//! The status lists 20 test files without a result. A named one behind them
//! has a reason too (032-1021, #392).
use super::{Repo, readers::readers_with};
use squeal_json::Value;
use std::fs;

#[test]
#[ignore = "requires pnpm install"]
fn a_named_file_says_why_it_has_no_result_also_behind_the_listed_ones() {
    let r = Repo::new();
    let config =
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#;
    readers_with(&r, 0, 0, config);
    // No key holds what is in the folder `.git`, so none of them is saved.
    for i in 10..32 {
        let body = "import {it} from 'vitest';import fs from 'node:fs';it('x',()=>{fs.readdirSync('.git')});\n";
        fs::write(r.root.join(format!("g{i}.test.mjs")), body).unwrap();
    }
    r.run(&["status", "--wait=60000", "."], 3);
    for name in ["g10.test.mjs", "g31.test.mjs"] {
        let v = r.status(&[name], 3);
        let reason = v["selection"]["testFiles"][0]["reason"].as_str().unwrap();
        let why = "no result: 3 runs in a row looked at names in .git that no key holds";
        assert!(reason.starts_with(why), "{name}: {reason}");
    }
}

/// 032-1263, 032-1266: beside a saved pass, the answer was "no result: no reason was kept".
#[test]
#[ignore = "requires pnpm install"]
fn a_stale_file_says_which_input_changed_since_its_result() {
    let r = Repo::new();
    let config = r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["*.node.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","at":"manual"}]}"#;
    fs::write(
        r.root.join("m.node.mjs"),
        "import test from 'node:test';import fs from 'node:fs';import {x} from './lib.mjs';\
         test('m',()=>{fs.readFileSync('.git/config');if(x!==1)throw Error('x')});\n",
    )
    .unwrap();
    readers_with(&r, 0, 0, config);
    let set = |value: &str| {
        let set = r.cmd("git").args(["config", "probe.x", value]).status();
        assert!(set.unwrap().success());
    };
    let why = || {
        r.run(&["status", "--wait=60000", "lib.test.mjs"], 0);
        let v = r.status(&["m.node.mjs"], 3);
        let file = &v["selection"]["testFiles"][0];
        assert_eq!(file["state"], Value::from("stale"), "{file}");
        file["reason"].as_str().unwrap().to_owned()
    };
    r.run(&["status", "--wait=60000", "m.node.mjs"], 0);
    set("hidden-value");
    let said = why();
    assert!(
        said.starts_with("its saved result is from revision "),
        "{said}"
    );
    assert!(
        said.ends_with("; changed since then: the Git settings of the repository"),
        "{said}"
    );
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // edited\n").unwrap();
    let said = why();
    assert!(
        said.ends_with("the Git settings of the repository, lib.mjs"),
        "{said}"
    );
    // A new result has only what came after it.
    r.run(&["status", "--wait=60000", "m.node.mjs"], 0);
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // again\n").unwrap();
    let said = why();
    assert!(said.ends_with("; changed since then: lib.mjs"), "{said}");
}
