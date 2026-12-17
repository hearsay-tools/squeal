use super::*;
use squeal_scheduler::{Grant, Kind};

// Count requests at the real Vitest host, not adapter cache hits or retained graphs.
fn start(t: &Scratch) -> WorktreeEngine {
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
        r#"
import {appendFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
if (!globalThis.listening) {
  globalThis.listening = true;
  createInterface({input:process.stdin}).on('line', line => {
    const {m,a} = JSON.parse(line.slice(20));
    if (m === 'closure') appendFileSync('../calls', a[0].path+'\n');
  });
}
export default {test:{cache:false,include:['*.test.mjs'],isolate:false,maxWorkers:3}};
"#,
    );
    t.write(
        "a.test.mjs",
        r#"import {it} from 'vitest'; import n from './n.mjs';
import {existsSync,writeFileSync} from 'node:fs';
it('a',async()=>{writeFileSync('../entered',String(n));
while(existsSync('../gate')) await new Promise(r=>setTimeout(r,10));});"#,
    );
    for i in 0..34 {
        t.write(
            &format!("b{i}.test.mjs"),
            "import {it} from 'vitest'; it('b',()=>{});",
        );
    }
    WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
}
fn vitest(t: &Scratch) -> WorktreeEngine {
    let mut e = start(t);
    ready(&mut e);
    assert_eq!(calls(t).len(), 35);
    e
}
fn ready(e: &mut WorktreeEngine) {
    until(|| {
        pump(e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.control().ready
    });
}
fn calls(t: &Scratch) -> Vec<String> {
    let file = t.0.join("calls");
    let data = fs::read_to_string(&file).unwrap();
    fs::write(file, "").unwrap();
    data.lines().map(String::from).collect()
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn incremental_edit_only_fetches_readers_but_structure_and_settings_relist() {
    let t = Scratch::new("incremental");
    let mut e = vitest(&t);
    t.write("n.mjs", "export default 2;");
    assert!(!e.confirm_inputs(1000).unwrap());
    ready(&mut e);
    assert_eq!(calls(&t), ["a.test.mjs"]);
    for name in ["add", "delete", "config"] {
        match name {
            "add" => t.write("extra.mjs", "export default 1;"),
            "delete" => fs::remove_file(t.0.join("repo/extra.mjs")).unwrap(),
            _ => t.write(
                "squeal.config.json",
                r#"{"coverage":{"enabled":false},"lint":{"enabled":false}}"#,
            ),
        }
        assert!(!e.confirm_inputs(1000).unwrap());
        ready(&mut e);
        assert_eq!(calls(&t).len(), 35, "{name}");
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn clean_completion_reuses_inventory_but_mid_run_edit_rejects_it() {
    let t = Scratch::new("terminal");
    let mut e = vitest(&t);
    let file = e
        .status()
        .files
        .into_iter()
        .find(|f| f.file.path == "a.test.mjs")
        .unwrap()
        .file;
    e.request_forced(std::slice::from_ref(&file), 10000)
        .unwrap();
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    // The first Vitest run reports a new snapshot read. It must rekey;
    // repeating the same observation must not invalidate the index again.
    assert_eq!(calls(&t).len(), 35);
    e.request_forced(std::slice::from_ref(&file), 10000)
        .unwrap();
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    assert!(calls(&t).is_empty());
    fs::remove_file(t.0.join("entered")).unwrap();
    fs::write(t.0.join("gate"), "").unwrap();
    e.request_forced(&[file], 10000).unwrap();
    until(|| {
        pump(&mut e, 0);
        t.0.join("entered").exists()
    });
    t.write("n.mjs", "export default 42;");
    fs::remove_file(t.0.join("gate")).unwrap();
    assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    assert!(calls(&t).iter().any(|name| name == "a.test.mjs"));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_width_table_bounds_the_three_worker_offer() {
    let t = Scratch::new("width");
    let mut e = vitest(&t);
    let files: Vec<_> = e.status().files.into_iter().map(|f| f.file).collect();
    e.request_backlog(&files).unwrap();
    until(|| {
        e.step_with(
            0,
            1000,
            |ask| {
                assert_eq!(ask.kind, Kind::Backlog);
                assert_eq!((ask.least, ask.want), (2, 3));
                Some(Grant::local(3))
            },
            |_| {},
        )
        .unwrap();
        e.active_tier().is_some()
    });
    assert_eq!(e.active_tier().unwrap().files.len(), 35);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn periodic_noop_keeps_the_live_index() {
    let t = Scratch::new("periodic");
    let mut e = vitest(&t);
    let epoch = e.ledger().epoch();
    pump(&mut e, 30_000);
    assert!(e.control().ready);
    assert_eq!(e.ledger().epoch(), epoch);
    assert!(calls(&t).is_empty());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn discovery_submits_a_window_and_progress_never_sleeps() {
    let t = Scratch::new("pipeline");
    let mut e = start(&t);
    until(|| {
        let count = e.discovered_closures();
        let wake = e.step(0, 1000).unwrap();
        if count < e.discovered_closures() {
            assert_eq!(wake, 0);
        }
        if let Some((token, _)) = e.pending() {
            e.ack(token).unwrap();
        }
        t.0.join("calls").exists()
    });
    // Without another owner step, the rest of the window still reaches JS.
    until(|| {
        fs::read_to_string(t.0.join("calls"))
            .unwrap()
            .lines()
            .count()
            >= 32
    });
    ready(&mut e);
    let names = calls(&t);
    assert_eq!(names.len(), 35);
    assert!(names.is_sorted());
    e.shutdown().unwrap();
}
