use super::*;

fn fixture(t: &Scratch) -> WorktreeEngine {
    t.write(".gitignore", "node_modules/\n");
    fs::create_dir(t.0.join("repo/node_modules")).unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        t.0.join("repo/node_modules/vitest"),
    )
    .unwrap();
    t.write("package.json", r#"{"type":"module"}"#);
    t.write("squeal.config.json", r#"{"coverage":{"enabled":false}}"#);
    t.write(
        "vitest.config.mjs",
        r#"import {appendFileSync} from 'node:fs';
appendFileSync('../starts', `${process.pid}\n`);
export default {test:{cache:false,include:['a.test.mjs']}};"#,
    );
    t.write(
        "a.test.mjs",
        r#"import {it} from 'vitest';
import {existsSync,writeFileSync} from 'node:fs';
it('batch', {timeout:30000}, async () => {
    writeFileSync('../entered','');
    while (existsSync('../gate')) await new Promise(done => setTimeout(done, 10));
});"#,
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.enable_kit();
    until(|| {
        pump(&mut e, 0);
        e.control().ready
    });
    e
}

fn batch(e: &mut WorktreeEngine) {
    e.request_forced(&[e.status().files[0].file.clone()], 60_000)
        .unwrap();
    until(|| {
        pump(e, 0);
        e.control().executing
    });
    assert_eq!(e.active_tier().unwrap().kind, Kind::Batch);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn sequential_batches_use_the_listing_host_even_after_an_expired_confirmation() {
    let t = Scratch::new("reuse");
    let mut e = fixture(&t);
    let hosts = e.status().hosts;
    assert_eq!(hosts.len(), 1);
    for _ in 0..2 {
        batch(&mut e);
        assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
        assert_eq!(e.status().hosts, hosts);
        let starts = fs::read_to_string(t.0.join("starts")).unwrap();
        assert_eq!(starts, format!("{}\n", hosts[0]));
        let err = e.poll_confirm_inputs(1000, Instant::now()).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::TimedOut);
        assert!(e.control().last_loss.is_none());
        assert!(e.confirm_inputs(1001).unwrap());
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn edit_of_a_running_batch_member_finishes_beside_it_without_cancelling_it() {
    let t = Scratch::new("beside");
    fs::write(t.0.join("gate"), "").unwrap();
    let mut e = fixture(&t);
    let batch_pid = e.status().hosts[0];
    batch(&mut e);
    until(|| {
        pump(&mut e, 0);
        t.0.join("entered").exists()
    });
    t.write(
        "a.test.mjs",
        "import {it} from 'vitest'; it('edit',()=>{});",
    );
    e.reconcile();
    let edit = result(&mut e, 0);
    assert_eq!(edit.files[0].decision, Decision::Accepted, "{edit:?}");
    assert_eq!(e.active_tier().unwrap().kind, Kind::Batch);
    assert!(e.control().executing);
    // The original adapter is still running. Neither listing nor the edit
    // used it, and those two sessions were independent of each other.
    let starts = fs::read_to_string(t.0.join("starts")).unwrap();
    let pids: Vec<i64> = starts.lines().map(|p| p.parse().unwrap()).collect();
    assert_eq!(pids.len(), 3);
    assert_eq!(pids[0], batch_pid);
    assert_eq!(pids[1], e.status().hosts[0]);
    assert_ne!(pids[0], pids[1]);
    assert!(!pids[..2].contains(&pids[2]));
    fs::remove_file(t.0.join("gate")).unwrap();
    let stale = result(&mut e, 0);
    assert_ne!(stale.files[0].decision, Decision::Accepted);
    assert_eq!(e.take_kit_run().unwrap().delivered, None);
    assert!(e.status().files[0].current);
    assert!(e.control().last_loss.is_none());
    e.shutdown().unwrap();
}

#[path = "batch/paired.rs"]
mod paired;
