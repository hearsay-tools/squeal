//! K8: cut a live, partially run file. A lost host is not a cancellation.
use super::*;
use std::os::unix::fs::symlink;

fn held(t: &Scratch, path: &str, replacement: &str) {
    let mut engine = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let start = Instant::now();
    let marker = t.0.join("repo/holds.started");
    while !marker.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "{:?}",
            engine.status()
        );
        assert!(pump(&mut engine, start.elapsed().as_millis() as u64).is_none());
        assert!(engine.status().problem.is_none(), "{:?}", engine.status());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(engine.status().running);
    engine.cancel().unwrap();
    let batch = next(&mut engine, start);
    assert_eq!(batch.end, End::Cancelled, "{batch:?}");
    assert_eq!(batch.files.len(), 1);
    let file = &batch.files[0];
    assert_eq!(file.file.path, path);
    assert_eq!(file.decision, Decision::Cancelled, "{batch:?}");
    assert!(file.states.is_empty() && file.failures.is_empty() && file.transitions.is_empty());
    assert!(!engine.status().files[0].current);
    t.write(path, replacement);
    engine.reconcile();
    let batch = next(&mut engine, start);
    assert_eq!(batch.end, End::Completed, "{batch:?}");
    let file = &batch.files[0];
    assert_eq!(file.file.path, path);
    assert_eq!(file.decision, Decision::Accepted, "{batch:?}");
    assert_eq!(file.states[0].outcome, Outcome::Pass);
    engine.shutdown().unwrap();
}

fn next(engine: &mut WorktreeEngine, start: Instant) -> ResultBatch {
    let mut batch = None;
    until(|| {
        batch = pump(engine, start.elapsed().as_millis() as u64);
        assert!(engine.status().problem.is_none(), "{:?}", engine.status());
        batch.is_some()
    });
    batch.unwrap()
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_stop() {
    let t = Scratch::new("vitest");
    let root = t.0.join("repo");
    fs::remove_file(root.join("a.test.mjs")).unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
    symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        root.join("node_modules/vitest"),
    )
    .unwrap();
    t.write(".gitignore", "node_modules/\nholds.started\n");
    t.write(
        "package.json",
        r#"{"name":"kit","private":true,"type":"module"}"#,
    );
    t.write(
        "vitest.config.ts",
        r#"export default { test: { include: ['cut.test.ts'] } };"#,
    );
    t.write("squeal.config.json", r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"runner":{"timeoutMs":120000}}"#);
    t.write(
        "cut.test.ts",
        r#"import {writeFileSync} from 'node:fs';
import {it} from 'vitest';
it('cut', () => {});
it('holds', { timeout: 600_000 }, async () => {
    writeFileSync(new URL('./holds.started', import.meta.url), '');
    await new Promise(done => setTimeout(done, 600_000));
});"#,
    );
    held(
        &t,
        "cut.test.ts",
        "import {it} from 'vitest'; it('cut', () => {});",
    );
}
