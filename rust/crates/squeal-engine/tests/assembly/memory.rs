//! 032-891. What a run is when the memory of the machine runs out.
use super::*;

/// The test process and its host tell their value.
const TELL: &str = "const of=p=>fs.readFileSync(`/proc/${p}/oom_score_adj`,'utf8').trim();fs.writeFileSync('../told',of(process.pid)+' '+of(process.ppid))";

/// The kernel ends a run before the daemon, whose loss costs every worktree.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_runner_and_its_tests_end_before_the_daemon() {
    let own = fs::read_to_string("/proc/self/oom_score_adj").unwrap();
    let own: i32 = own.trim().parse().unwrap();
    let want = (own.max(0) + 500).min(1000);
    let vitest = Scratch::new("vitest");
    scratch::project(&vitest, "", &[], &[], TELL);
    let node = Scratch::new("node");
    node.write(
        "a.test.mjs",
        &format!(
            "import test from 'node:test';import fs from 'node:fs';test('works',()=>{{{TELL}}});"
        ),
    );
    node.write("squeal.config.json", r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    for t in [vitest, node] {
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        until(|| {
            pump(&mut e, 0);
            assert!(e.status().problem.is_none(), "{:?}", e.status());
            fs::read_to_string(t.0.join("told")).is_ok_and(|s| !s.is_empty())
        });
        e.shutdown().unwrap();
        let told = fs::read_to_string(t.0.join("told")).unwrap();
        assert_eq!(told, format!("{want} {want}"), "{:?}", t.0);
    }
}
