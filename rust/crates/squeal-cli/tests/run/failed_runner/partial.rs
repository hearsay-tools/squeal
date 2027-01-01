//! 032-1416: while a runner cannot list, one of its tests may read a source or
//! lie in a folder. So only a wait for listed test files can say "pass".
use super::*;

const SPEC: &str = "import {it,expect} from 'vitest'; import {both} from './both.mjs'; it('v',()=>expect(both).toBe(1));";
/// A word of the line that a pass has too.
const CURRENT: &str = "no known failures; 1 test file, each with a current result";

/// `both.mjs` is read by a test of each runner.
fn read_by_both(r: &Repo) {
    r.put("both.mjs", "export const both = 1;");
    r.put(
        "x.test.mjs",
        "import test from 'node:test'; import './both.mjs'; test('x',()=>{});",
    );
    r.put("v.spec.mjs", SPEC);
}
/// The named wait ends without a verdict and says which runner is missing.
fn no_verdict(r: &Repo, args: &[&str]) -> Value {
    let v = status(r, args, 3)["selection"].clone();
    assert_eq!(v["result"], "none", "{args:?}: {v:?}");
    assert_eq!(v["reason"], "runner-failed", "{args:?}: {v:?}");
    assert_eq!(v["complete"], Value::Bool(false), "{args:?}: {v:?}");
    let text = r.cli(&[&["status"], args].concat(), 3);
    assert!(text.contains(NAMED), "{args:?}: {text}");
    assert!(!text.contains("no runner here can list"), "{text}");
    v
}
fn run(r: &Repo, paths: &[&str], code: i32) -> String {
    let args = [&["run", "tests"], paths, &["--wait", "20000"]].concat();
    r.cli(&args, code)
}

#[test]
fn only_named_test_files_pass_while_a_runner_cannot_list() {
    let r = mixed(NODE);
    fs::create_dir(r.root.join("unit")).unwrap();
    r.put(
        "unit/u.test.mjs",
        "import test from 'node:test'; test('u',()=>{});",
    );
    read_by_both(&r);
    r.cli(&["warmup"], 3);
    for args in [
        &["--wait", "10000", "both.mjs"][..],
        // Without a wait it is the same question.
        &["both.mjs"],
        &["--wait", "10000", "unit"],
        &["--wait", "10000", "."],
        &["--wait", "10000", "x.test.mjs", "both.mjs"],
        &["--wait", "10000", "both.mjs", "unit"],
    ] {
        no_verdict(&r, args);
    }
    let text = r.cli(&["status", "--wait", "10000", "both.mjs"], 3);
    let why = "a test file of the failed runner may read both.mjs";
    assert!(text.contains(why) && text.contains(CURRENT), "{text}");
    let text = r.cli(&["status", "--wait", "10000", "unit"], 3);
    let why = "a test file of the failed runner may lie in unit";
    assert!(text.contains(why), "{text}");
    for paths in [&["both.mjs"][..], &["x.test.mjs", "both.mjs"]] {
        let text = run(&r, paths, 3);
        incomplete(&text);
        assert!(text.contains("from the other runners: no known"), "{text}");
    }

    // The files of the healthy runner have all that they need.
    for paths in [&["x.test.mjs"][..], &["x.test.mjs", "unit/u.test.mjs"]] {
        let args = [&["status", "--wait", "10000"], paths].concat();
        assert!(r.cli(&args, 0).contains("no known failures"));
        assert!(run(&r, paths, 0).contains("completed at revision"));
    }

    // What is known to fail needs no other runner.
    r.put(
        "x.test.mjs",
        "import test from 'node:test'; import './both.mjs'; test('x',()=>{throw Error('ouch')});",
    );
    for paths in [&["both.mjs"][..], &["."], &["x.test.mjs", "unit"]] {
        let args = [&["--wait", "20000"], paths].concat();
        let v = status(&r, &args, 1)["wait"].clone();
        assert_eq!(v["result"], "fail", "{v:?}");
    }
    assert!(run(&r, &["both.mjs"], 1).contains("1 known failure"));
    // A diff can change what a test of the failed runner reads.
    r.put(
        "x.test.mjs",
        "import test from 'node:test'; import './both.mjs'; test('x',()=>{});",
    );
    let git = |args: &[&str]| {
        let mut cmd = r.cmd("git");
        cmd.args(["-c", "user.name=x", "-c", "user.email=x@example.org"]);
        assert!(cmd.args(args).status().unwrap().success(), "{args:?}");
    };
    git(&["add", "-A"]);
    git(&["commit", "-qm", "base"]);
    r.put("both.mjs", "export const both = 1; // changed");
    incomplete(&run(&r, &["--base", "HEAD"], 3));
}

#[test]
fn a_wait_for_the_edits_does_not_speak_for_a_failed_runner() {
    let r = mixed(NODE);
    read_by_both(&r);
    r.put("spec_only.mjs", "export const a = 1;");
    r.cli(&["warmup"], 3);
    r.put("spec_only.mjs", "export const a = 2;");
    let mut said = String::new();
    until(|| {
        said = r.cli(&["status", "--wait", "5000"], 0);
        said.contains("Returned on quiet")
    });
    assert!(said.contains(NAMED), "{said}");
    assert!(
        said.contains("no test file of the runners that can list"),
        "{said}"
    );
}

/// Both runners list and pass. Then Vitest cannot start, and an edit breaks its
/// test. `stops` is the line of its config that does that while `../stop` exists.
fn breaks(stops: &str, wait: &str) {
    let r = Repo::new();
    r.only_vitest("cache:false", "");
    r.put("squeal.config.json", &config(NODE));
    let good = "export default {test:{include:['*.spec.mjs']}};";
    r.put("vitest.config.mjs", good);
    read_by_both(&r);
    r.cli(&["run", "--all", "--wait", "40000"], 0);
    r.cli(&["status", "--wait", "20000", "both.mjs"], 0);
    r.put("vitest.config.mjs", &format!("{stops}\n{good}"));
    r.put("both.mjs", "export const both = 2;");
    let v = no_verdict(&r, &["--wait", wait, "both.mjs"]);
    assert!(!v["testFiles"].as_array().unwrap().is_empty(), "{v:?}");
    incomplete(&run(&r, &["both.mjs"], 3));
    let own = r.cli(&["status", "--wait", "10000", "x.test.mjs"], 0);
    assert!(own.contains(CURRENT), "{own}");
    // Its test has no result, and gets one without another edit.
    let edits = r.cli(&["status", "--wait", "10000"], 0);
    // A start that hangs goes on, and the wait with it.
    let ends =
        ["Returned on timeout", "Returned on quiet"][usize::from(stops.starts_with("throw"))];
    assert!(
        edits.contains(ends) && edits.contains("(1 unknown)"),
        "{edits}"
    );
    assert!(!edits.contains("Nothing left runs by itself"), "{edits}");
    // Vitest is back, and its test was broken all the time. A start that began
    // before the repair can still end a wait, without a verdict and never as a pass.
    r.put("vitest.config.mjs", good);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let v = loop {
        let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
        cmd.args(["status", "--json", "--wait", "20000", "both.mjs"]);
        let out = cmd.output().unwrap();
        let v = parse(str::from_utf8(&out.stdout).unwrap()).unwrap()["selection"].clone();
        match out.status.code() {
            Some(1) => break v,
            Some(3) => assert!(std::time::Instant::now() < end, "{v:?}"),
            code => panic!("{code:?}: {v:?}"),
        }
    };
    assert_eq!(v["result"], "fail", "{v:?}");
    assert_eq!(v["complete"], Value::Bool(true), "{v:?}");
}

#[test]
#[ignore = "requires pnpm install"]
fn a_vitest_that_throws_leaves_no_pass_for_a_source_it_reads_too() {
    breaks("throw Error('config is broken');", "20000");
}

/// Its start ends after the 30 s that a runner has for it.
#[test]
#[ignore = "requires pnpm install"]
fn a_vitest_that_hangs_leaves_no_pass_for_a_source_it_reads_too() {
    breaks("await new Promise(r => setInterval(r, 1e9));", "60000");
}
