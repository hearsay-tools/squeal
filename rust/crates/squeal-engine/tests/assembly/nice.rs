//! 032-601. A local runner and what it starts run at `runner.nice`, 10 when
//! nobody set it, so that a run gives way to the person's own work.
use super::*;

/// What this test process runs at. A runner is never raised above it.
fn own() -> i32 {
    let pid = std::process::id().to_string();
    let out = Command::new("ps")
        .args(["-o", "nice=", "-p", &pid])
        .output()
        .unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

/// The test file writes the nice value of its own process and of its parent.
const TELL: &str = "const os=await import('node:os');fs.writeFileSync('../nice',os.getPriority()+' '+os.getPriority(process.ppid))";

fn told(t: &Scratch, runner: &str) -> String {
    t.write("squeal.config.json", &format!(r#"{{{runner}"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#));
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        fs::read_to_string(t.0.join("nice")).is_ok_and(|s| !s.is_empty())
    });
    e.shutdown().unwrap();
    fs::read_to_string(t.0.join("nice")).unwrap()
}

fn check(settings: &str, want: i32) {
    // 0 leaves a runner at what this process has, which can be below 0 (macOS CI).
    let want = if want == 0 { own() } else { want.max(own()) };
    let want = format!("{want} {want}");
    let t = Scratch::new("vitest");
    scratch::project(&t, "", &[], &[], TELL);
    assert_eq!(told(&t, settings), want, "vitest");
    let t = Scratch::new("node");
    t.write("a.test.mjs", &format!("import test from 'node:test';import fs from 'node:fs';test('works',async()=>{{{TELL}}});"));
    let entry = r#""nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"#;
    assert_eq!(told(&t, &format!("{entry}{settings}")), want, "node:test");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn local_runners_give_way_by_default() {
    check("", 10);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn local_runners_run_at_the_configured_nice_value() {
    check(r#""runner":{"nice":15},"#, 15);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_nice_value_of_zero_leaves_local_runners_alone() {
    check(r#""runner":{"nice":0},"#, 0);
}
