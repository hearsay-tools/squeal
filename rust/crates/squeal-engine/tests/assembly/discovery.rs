use super::*;
use squeal_scheduler::{Grant, Kind};

// Count requests at the real Vitest host, not adapter cache hits or retained graphs.
fn vitest(t: &Scratch) -> WorktreeEngine {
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
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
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
