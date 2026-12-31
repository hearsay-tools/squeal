//! 032-1283: a hook names an edited file that no test reads, but never the
//! configuration of the runner: each test depends on that.
use super::{Repo, queue::hook};
use std::{
    fs,
    time::{Duration, Instant},
};

const HINT: &str = "No result for ";

#[test]
#[ignore = "requires pnpm install"]
fn the_configuration_of_the_runner_is_no_file_without_tests() {
    let r = Repo::new();
    fs::remove_file(r.root.join("x.test.mjs")).unwrap();
    let configuration = [
        (
            "vitest.config.mjs",
            "import {include} from './shared.mjs';export default {test:{cache:false,include,\
             setupFiles:['./setup.mjs'],globalSetup:['./global.mjs']}};",
        ),
        ("shared.mjs", "export const include=['*.test.mjs'];"),
        ("setup.mjs", "import './setup-lib.mjs';"),
        ("setup-lib.mjs", "export {};"),
        ("global.mjs", "export default ()=>{};"),
    ];
    for (name, text) in [
        (".gitignore", "node_modules/\n"),
        ("package.json", r#"{"type":"module"}"#),
        ("squeal.config.json", r#"{"coverage":{"enabled":false}}"#),
        ("a.test.mjs", "import {it} from 'vitest';it('a',()=>{});"),
        ("other.mjs", "export {};"),
    ]
    .iter()
    .chain(&configuration)
    {
        fs::write(r.root.join(name), text).unwrap();
    }
    r.modules();
    r.git(&["add", "-A"]);
    r.git(&["commit", "-qm", "files"]);
    hook(&r, "s", "session-start", "SessionStart");
    let current = || r.status(&["--wait=30000", "a.test.mjs"], 0);
    current();

    let edit = |name: &str, text: &str| {
        fs::write(r.root.join(name), format!("{text}//edit\n")).unwrap();
        current();
        hook(&r, "s", "post-tool-batch", "PostToolBatch")
    };
    let mut told = String::new();
    for (name, text) in configuration {
        told += &edit(name, text);
    }
    // A file that an earlier hook left out would be named beside this one.
    told += &edit("other.mjs", "export {};");
    let end = Instant::now() + Duration::from_secs(20);
    while !told.contains("other.mjs") {
        assert!(Instant::now() < end, "{told}");
        std::thread::sleep(Duration::from_millis(100));
        told += &hook(&r, "s", "post-tool-batch", "PostToolBatch");
    }
    assert_eq!(told.matches(HINT).count(), 1, "{told}");
    let line = "No result for other.mjs: no test Squeal runs reads it.";
    assert!(told.contains(line), "{told}");
}
