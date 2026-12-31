//! The status lists 20 test files without a result. A named one behind them
//! has a reason too (032-1021, #392).
use super::{Repo, readers::readers_with};
use squeal_json::parse;
use std::{
    fs,
    time::{Duration, Instant},
};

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

const NAMED: [&str; 3] = ["status", "--json", "m.test.mjs"];

/// 032-1263, 032-1266: beside a saved pass, the answer was "no result: no reason was kept".
#[test]
#[ignore = "requires pnpm install"]
fn a_stale_file_says_which_input_changed_since_its_result() {
    let r = Repo::new();
    let config = r#"{"coverage":{"enabled":false},"checks":[{"name":"suite","runner":"vitest","at":"manual"}]}"#;
    fs::write(
        r.root.join("m.test.mjs"),
        "import {test} from 'vitest';import fs from 'node:fs';import {x} from './lib.mjs';\
         test('m',()=>{fs.readFileSync('.git/config');if(x!==1)throw Error('x')});\n",
    )
    .unwrap();
    readers_with(&r, 0, 0, config);
    let set = |value: &str| {
        let set = r.cmd("git").args(["config", "probe.x", value]).status();
        assert!(set.unwrap().success());
    };
    let ran = || r.run(&["run", "suite", "--wait", "60000"], 0);
    // Nothing runs it by itself, and a moment later the daemon knows of the change.
    let why = |change: &dyn Fn()| {
        change();
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let out = r.cmd(env!("CARGO_BIN_EXE_squeal")).args(NAMED).output();
            let v = parse(std::str::from_utf8(&out.unwrap().stdout).unwrap()).unwrap();
            let file = &v["selection"]["testFiles"][0];
            // What changed in `.git` is written beside the new keys, not with them.
            let reason = file["reason"].as_str().unwrap_or_default();
            if file["state"] == "stale" && reason.contains("changed since then: ") {
                return reason.to_owned();
            }
            assert!(Instant::now() < end, "{file}");
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    ran();
    let said = why(&|| set("hidden-value"));
    assert!(
        said.starts_with("its saved result is from revision "),
        "{said}"
    );
    assert!(
        said.ends_with("; changed since then: the Git settings of the repository"),
        "{said}"
    );
    let lib = |text: &str| fs::write(r.root.join("lib.mjs"), text).unwrap();
    let edit = || {
        let revision = || r.status(&[], 0)["revision"].as_i64();
        let before = revision();
        lib("export const x = 1; // edited\n");
        let end = Instant::now() + Duration::from_secs(20);
        while revision() == before {
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let said = why(&edit);
    assert!(
        said.ends_with("the Git settings of the repository, lib.mjs"),
        "{said}"
    );
    // A new result has only what came after it.
    ran();
    let said = why(&|| lib("export const x = 1; // again\n"));
    assert!(said.ends_with("; changed since then: lib.mjs"), "{said}");
}
