//! 032-1356. A test of a first part writes a file that it reads itself, and the
//! engine sees that while the test runs. Its run goes on and has its result.
use super::*;

/// How often the test began, and whether its failure was told.
fn writes(created: bool, there: bool) -> (usize, bool) {
    let t = Scratch::new("first-outputs");
    let paths = r#""tests":["a.test.mjs"],"paths":["made"]"#;
    let runtime = format!(r#"[{{"project":"app",{paths},"createdByRun":{created}}}]"#);
    t.write(
        "squeal.config.json",
        &format!(
            r#"{{"nodeTest":[{{"name":"app","include":["**/*.test.mjs"]}}],"runtimeFiles":{runtime},"coverage":{{"enabled":false}}}}"#
        ),
    );
    t.write(
        "a.test.mjs",
        "import test from 'node:test';import './n.mjs';import fs from 'node:fs';
test('writes',async()=>{fs.appendFileSync('../starts','x');fs.writeFileSync('made',String(Date.now()));await new Promise(r=>setTimeout(r,1100));throw Error('wrong')});",
    );
    if there {
        t.write("made", "ready");
    }
    for i in 0..7 {
        let text = "import test from 'node:test';test('other',()=>{});";
        t.write(&format!("other{i}.test.mjs"), text);
    }
    let mut reg = t.reg();
    (reg.whole_listing, reg.long_listing) = (3, 0);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let mut log = Log::default();
    log.rest(&mut e);
    let begun = || fs::read_to_string(t.0.join("starts")).map_or(0, |s| s.len());
    let before = begun();
    t.write("n.mjs", "export default 2;");
    e.reconcile();
    let (start, mut seen, mut failed, mut partial) = (Instant::now(), before, false, false);
    until_in(23, || {
        let now = start.elapsed().as_millis() as u64;
        if let Some(b) = pump(&mut e, now) {
            let mut of = b.files.iter().filter(|f| f.file.path == "a.test.mjs");
            failed |= of.any(|f| f.states.iter().any(|s| s.outcome == Outcome::Fail));
        }
        partial |= e.partial_inventory();
        if begun() > seen {
            seen = begun();
            e.reconcile();
        }
        failed || now > 12_000 || seen - before >= 8
    });
    assert!(partial, "the scene has a first part");
    e.shutdown().unwrap();
    (seen - before, failed)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_test_that_writes_its_declared_file_runs_once_and_tells_its_failure() {
    for (created, there) in [(true, true), (false, true), (true, false)] {
        let told = writes(created, there);
        assert_eq!(told, (1, true), "createdByRun {created}, there {there}");
    }
}
