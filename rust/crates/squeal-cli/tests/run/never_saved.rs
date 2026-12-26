//! 032-874: no result is ever saved of a test that imports from a nested
//! repository. A warm-up ends beside it, and nothing calls it passed.
use super::{FAIL, repo::Repo};
use squeal_json::Value;
use std::{fs, time::Instant};

const D: &str = "d.test.mjs";
const NAMED: &str = "No result of 1 test file can be saved";

fn repo() -> Repo {
    let r = Repo::new();
    fs::create_dir(r.root.join("sub")).unwrap();
    let init = r.cmd("git").args(["init", "-q", "sub"]).status();
    assert!(init.unwrap().success());
    r.put("sub/x.mjs", "export default 1;");
    r.put(
        D,
        "import x from './sub/x.mjs'; import test from 'node:test'; test('nested',()=>x);",
    );
    r
}
#[track_caller]
fn ended(text: &str) {
    assert!(text.contains(NAMED), "{text}");
    for wrong in [
        "No verdict",
        "no verdict",
        "every test file",
        "run squeal warmup again",
    ] {
        assert!(!text.contains(wrong), "{wrong}: {text}");
    }
}

#[test]
fn a_warm_up_ends_beside_a_test_that_keeps_no_result() {
    let r = repo();
    let start = Instant::now();
    // Unknown is no pass, also when nothing more can be done about it.
    ended(&r.cli(&["warmup"], 3));
    ended(&r.cli(&["warmup"], 3));
    assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());

    let status = r.json(&["status", "--json"], 0);
    assert_eq!(status["fullSuite"]["atCurrentRevision"], Value::Bool(false));
    let all = r.cli(&["run", "--all", "--wait", "3000"], 3);
    assert!(!all.contains("every test file"), "{all}");
    let mut named = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let named = named
        .args(["status", "--wait", "3000", D])
        .output()
        .unwrap();
    assert_eq!(named.status.code(), Some(3), "{named:?}");

    // The set-up itself is complete, and to repeat it changes nothing.
    let mut setup = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let args = ["setup", "--yes", "--harness=claude-code", "--no-trust"];
    let setup = setup.args(args).output().unwrap();
    assert_eq!(setup.status.code(), Some(0), "{setup:?}");
    ended(&String::from_utf8(setup.stdout).unwrap());

    // A known failure of another file keeps its exit code.
    r.put("y.test.mjs", FAIL);
    let text = r.cli(&["warmup"], 1);
    ended(&text);
    assert!(text.contains("ouch"), "{text}");
}
