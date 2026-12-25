//! 032-737. A run that crashed or took too long leaves files without a result.
//! They ran, so nothing may say that they never did, and the reason is known.
use super::Repo;
use std::{os::unix::fs::symlink, path::Path};

const KILLS: &str = "process.kill(process.pid,'SIGKILL');await new Promise(()=>{})";

fn vitest(body: &str) -> String {
    format!("import {{it}} from 'vitest';it('works',async()=>{{{body}}});")
}

fn node_test(body: &str) -> String {
    format!("import test from 'node:test';test('works',async()=>{{{body}}});")
}

fn repo(config: &str) -> Repo {
    let r = Repo::new();
    let _ = std::fs::remove_file(r.root.join("x.test.mjs"));
    r.put(
        "squeal.config.json",
        &format!(
            r#"{{{config}"baseline":{{"onStart":"lookup-only"}},"coverage":{{"enabled":false}}}}"#
        ),
    );
    r
}

pub(super) fn vitest_modules(r: &Repo) {
    let vitest_of_ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
    let modules = r.root.join("node_modules");
    let _ = std::fs::create_dir(&modules);
    symlink(
        vitest_of_ours.canonicalize().unwrap(),
        modules.join("vitest"),
    )
    .unwrap();
    r.put(".gitignore", "node_modules/\n");
    r.put("package.json", r#"{"type":"module"}"#);
    r.put(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs']}};",
    );
}

fn vitest_repo() -> Repo {
    let r = repo("");
    vitest_modules(&r);
    r.put("a.test.mjs", &vitest(""));
    r.put("b.test.mjs", &vitest(KILLS));
    r.put("c.test.mjs", &vitest(""));
    r
}

/// Every surface that lists what has no result.
fn listed(r: &Repo) -> [String; 2] {
    [
        r.cli(&["status"], 0),
        r.cli(&["status", "--wait", "10000", "b.test.mjs"], 3),
    ]
}

#[test]
#[ignore = "requires pnpm install"]
fn files_whose_run_crashed_are_named_with_its_reason() {
    let r = vitest_repo();
    r.cli(&["start"], 0);
    let text = r.cli(&["run", "--all", "--wait", "20000"], 3);
    let none = "3 test files without a current result at revision";
    assert!(text.contains(none), "{text}");
    for file in ["a", "b", "c"] {
        let why = format!("\n  {file}.test.mjs: vitest: ");
        assert!(text.contains(&why), "{text}");
    }
    assert!(text.contains("Worker forks emitted error"), "{text}");
    for text in listed(&r) {
        assert!(!text.contains("never run"), "{text}");
        assert!(text.contains("result: vitest: unhandled error"), "{text}");
    }
    // An edit leaves the reason behind, a result does so too.
    r.put("b.test.mjs", &vitest(""));
    r.cli(&["run", "--all", "--wait", "20000"], 0);
    let text = r.cli(&["status", "--wait", "10000"], 0);
    assert!(!text.contains("without a result"), "{text}");
    assert!(!text.contains("Worker forks"), "{text}");
    // It had a result. Now it has none again, and at other inputs.
    r.put("b.test.mjs", &vitest(&format!("/* again */{KILLS}")));
    let text = r.cli(&["run", "--all", "--wait", "20000"], 3);
    assert!(text.contains("\n  b.test.mjs: vitest: "), "{text}");
    assert!(!text.contains("\n  a.test.mjs"), "{text}");
}

#[test]
fn a_file_past_its_time_limit_is_named_with_the_limit() {
    let r = repo(
        r#""nodeTest":[{"name":"app","include":["*.test.mjs"]}],"runner":{"timeoutMs":3000},"#,
    );
    r.put("package.json", r#"{"type":"module"}"#);
    r.put("a.test.mjs", &node_test(""));
    r.put(
        "b.test.mjs",
        &node_test("await new Promise(r=>setTimeout(r,600000))"),
    );
    r.cli(&["start"], 0);
    let text = r.cli(&["run", "--all", "--wait", "30000"], 3);
    let none = "1 test file without a current result at revision";
    assert!(text.contains(none), "{text}");
    let why = "\n  b.test.mjs: timed out after 3 s";
    assert!(text.contains(why), "{text}");
    for text in listed(&r) {
        assert!(!text.contains("never run"), "{text}");
        assert!(text.contains(" timed out after 3 s"), "{text}");
    }
    let why = "1 test file timed out after 3 s; Squeal does not run it again";
    assert!(r.cli(&["status"], 0).contains(why));
    // What a session hears is the state's own reason.
    r.put("b.test.mjs", &node_test(""));
    r.cli(&["run", "--all", "--wait", "20000"], 0);
    r.put(
        "b.test.mjs",
        &node_test("/**/await new Promise(r=>setTimeout(r,600000))"),
    );
    r.cli(&["run", "--all", "--wait", "30000"], 3);
    let why: String = r
        .db()
        .query_row(
            "SELECT DISTINCT summary FROM known_states WHERE outcome='unknown'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(why, "timed out after 3 s");
}
