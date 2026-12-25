//! 032-739. `squeal stop` ends a run. The files that had finished in it keep
//! their results, as in the stable, and only at the keys they ran at.
use super::{Repo, repairs::until, unresolved::vitest_modules};
use std::{fs, process::Child, time::Duration};

/// `a` passes, `c` fails and `b` never ends. Each tells when it runs.
fn repo() -> Repo {
    let r = Repo::new();
    fs::remove_file(r.root.join("x.test.mjs")).unwrap();
    r.put(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
    );
    vitest_modules(&r);
    for (name, body) in [
        ("a", ""),
        ("b", "await new Promise(()=>{setInterval(()=>{},1000)})"),
        ("c", "throw new Error('ouch')"),
    ] {
        r.put(&format!("{name}.test.mjs"), &test(name, body));
    }
    r
}
fn test(name: &str, body: &str) -> String {
    format!(
        "import {{it}} from 'vitest';import fs from 'node:fs';fs.appendFileSync('../ran-{name}','1');it('works',async()=>{{{body}}},900000);"
    )
}
fn ran(r: &Repo, name: &str) -> usize {
    fs::read(r.root.join(format!("../ran-{name}"))).map_or(0, |s| s.len())
}
/// `run --all` is under way, and only `b` has not ended.
fn hanging(r: &Repo) -> Child {
    r.cli(&["start"], 0);
    let run = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .args(["run", "--all", "--wait", "60000"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    until(|| ["a", "b", "c"].iter().all(|n| ran(r, n) == 1));
    std::thread::sleep(Duration::from_millis(1500));
    run
}
fn stop(r: &Repo, mut run: Child) {
    r.cli(&["stop"], 0);
    assert_eq!(run.wait().unwrap().code(), Some(3));
}
/// What the store has of each file's own check.
fn stored(r: &Repo) -> Vec<(String, String, String)> {
    r.db()
        .prepare(
            "SELECT c.test_path,s.outcome,s.validity FROM known_states s
             JOIN checks c ON c.id=s.check_id WHERE c.kind='test' ORDER BY 1",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
#[ignore = "requires pnpm install"]
fn a_stop_keeps_the_files_that_had_finished() {
    let r = repo();
    let run = hanging(&r);
    stop(&r, run);
    let row = |file: &str, outcome: &str| {
        let file = format!("{file}.test.mjs");
        (file, outcome.to_owned(), "current".to_owned())
    };
    assert_eq!(stored(&r), [row("a", "pass"), row("c", "fail")]);
    // The next daemon has them too, and runs neither again.
    r.cli(&["start"], 0);
    let [a, c] = ["a.test.mjs", "c.test.mjs"];
    let text = r.cli(&["run", "tests", a, c, "--wait", "20000"], 1);
    assert!(text.contains(c), "{text}");
    assert_eq!(["a", "b", "c"].map(|n| ran(&r, n)), [1, 1, 1]);
    let status = r.cli(&["status"], 0);
    assert!(status.contains("Known failures: 1 (1 test);"), "{status}");
}

#[test]
#[ignore = "requires pnpm install"]
fn an_edit_right_before_the_stop_is_not_current() {
    let r = repo();
    let run = hanging(&r);
    r.put("a.test.mjs", &test("a", "throw new Error('new')"));
    stop(&r, run);
    r.cli(&["start"], 0);
    let text = r.cli(&["run", "tests", "a.test.mjs", "--wait", "20000"], 1);
    assert!(text.contains("a.test.mjs"), "{text}");
    assert_eq!(ran(&r, "a"), 2);
}
