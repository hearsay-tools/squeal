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

const SUITE: &str =
    r#"{"coverage":{"enabled":false},"checks":[{"name":"suite","runner":"vitest","at":"manual"}]}"#;
const SINCE: &str = "; changed since then: ";

/// The reason of the stale `m.test.mjs`, once it has `part`. What changed in
/// `.git` is written beside the new keys, not with them.
fn reason(r: &Repo, part: &str) -> String {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let named = ["status", "--json", "m.test.mjs"];
        let out = r.cmd(env!("CARGO_BIN_EXE_squeal")).args(named).output();
        let v = parse(std::str::from_utf8(&out.unwrap().stdout).unwrap()).unwrap();
        let file = &v["selection"]["testFiles"][0];
        let reason = file["reason"].as_str().unwrap_or_default();
        if file["state"] == "stale" && reason.contains(part) {
            return reason.to_owned();
        }
        assert!(Instant::now() < end, "no {part}: {file}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// 032-1266: `git gc` moves the branch into another file, at the same commit.
#[test]
#[ignore = "requires pnpm install"]
fn a_packed_branch_is_no_new_commit() {
    let r = Repo::new();
    let git = |args: &[&str]| assert!(r.cmd("git").args(args).status().unwrap().success());
    let commit = || {
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.org"];
        git(&[&who[..], &["commit", "-q", "--allow-empty", "-m", "x"]].concat());
    };
    git(&["symbolic-ref", "HEAD", "refs/heads/main"]);
    commit();
    fs::write(
        r.root.join("m.test.mjs"),
        "import {test} from 'vitest';import fs from 'node:fs';import {x} from './lib.mjs';\
         test('m',()=>{fs.readFileSync('.git/HEAD');fs.readFileSync('.git/refs/heads/main');\
         if(x!==1)throw Error('x')});\n",
    )
    .unwrap();
    readers_with(&r, 0, 0, SUITE);
    r.run(&["run", "suite", "--wait", "60000"], 0);
    git(&["pack-refs", "--all"]);
    for _ in 0..20 {
        let said = reason(&r, "its saved result is from revision ");
        assert!(!said.contains(SINCE), "{said}");
        std::thread::sleep(Duration::from_millis(50));
    }
    let lib = "export const x = 1; // edited\n";
    fs::write(r.root.join("lib.mjs"), lib).unwrap();
    let said = reason(&r, "lib.mjs");
    assert!(said.ends_with("; changed since then: lib.mjs"), "{said}");
    let plain = r.run(&["status", "m.test.mjs"], 3);
    let line = "  1 pass: m.test.mjs; changed since then: lib.mjs; `";
    assert!(plain.contains(line), "{plain}");
    commit();
    let said = reason(&r, "commit");
    let both = "; changed since then: the commit of the branch, lib.mjs";
    assert!(said.ends_with(both), "{said}");
}

/// 032-1263, 032-1266: beside a saved pass, the answer was "no result: no reason was kept".
#[test]
#[ignore = "requires pnpm install"]
fn a_stale_file_says_which_input_changed_since_its_result() {
    let r = Repo::new();
    fs::write(
        r.root.join("m.test.mjs"),
        "import {test} from 'vitest';import fs from 'node:fs';import {x} from './lib.mjs';\
         test('m',()=>{fs.readFileSync('.git/config');if(x!==1)throw Error('x')});\n",
    )
    .unwrap();
    readers_with(&r, 0, 0, SUITE);
    let set = |value: &str| {
        let set = r.cmd("git").args(["config", "probe.x", value]).status();
        assert!(set.unwrap().success());
    };
    let ran = || r.run(&["run", "suite", "--wait", "60000"], 0);
    // Nothing runs it by itself, and a moment later the daemon knows of the change.
    let why = |change: &dyn Fn()| {
        change();
        reason(&r, SINCE)
    };
    ran();
    let said = why(&|| set("hidden-value"));
    assert!(
        said.starts_with("its saved result is from revision "),
        "{said}"
    );
    assert!(
        said.ends_with("; changed since then: the Git config file of the repository"),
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
        said.ends_with("the Git config file of the repository, lib.mjs"),
        "{said}"
    );
    // A new result has only what came after it.
    ran();
    let said = why(&|| lib("export const x = 1; // again\n"));
    assert!(said.ends_with("; changed since then: lib.mjs"), "{said}");
}
