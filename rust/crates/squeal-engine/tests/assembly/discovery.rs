use super::*;
use squeal_scheduler::{Grant, Kind};

// Count requests at the real Vitest host, not adapter cache hits or retained graphs.
pub(super) fn install(t: &Scratch) {
    t.write(".gitignore", "node_modules/\n");
    fs::create_dir(t.0.join("repo/node_modules")).unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        t.0.join("repo/node_modules/vitest"),
    )
    .unwrap();
    t.write("package.json", r#"{"type":"module"}"#);
}

fn start(t: &Scratch) -> WorktreeEngine {
    start_with(t, t.reg())
}

fn start_with(t: &Scratch, reg: Registration) -> WorktreeEngine {
    install(t);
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
    if (m === 'testFiles') appendFileSync('../lists', 'L');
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
    WorktreeEngine::start(reg, Seed::default(), 0).unwrap()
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
    let lists = t.0.join("lists");
    fs::write(&lists, "").unwrap();
    t.write("n.mjs", "export default 2;");
    assert!(!e.confirm_inputs(1000).unwrap());
    let targets = e.pending_withdrawal().unwrap();
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].path, "a.test.mjs");
    ready(&mut e);
    assert_eq!(calls(&t), ["a.test.mjs"]);
    assert_eq!(fs::read(&lists).unwrap(), b"");
    for name in ["add", "rename", "delete", "config"] {
        match name {
            "add" => t.write("extra.mjs", "export default 1;"),
            "rename" => fs::rename(t.0.join("repo/extra.mjs"), t.0.join("repo/new.mjs")).unwrap(),
            "delete" => fs::remove_file(t.0.join("repo/new.mjs")).unwrap(),
            _ => t.write(
                "squeal.config.json",
                r#"{"coverage":{"enabled":false},"lint":{"enabled":false}}"#,
            ),
        }
        assert!(!e.confirm_inputs(1000).unwrap());
        assert!(e.pending_withdrawal().is_none(), "{name}");
        ready(&mut e);
        assert_eq!(calls(&t).len(), 35, "{name}");
        assert!(!fs::read(&lists).unwrap().is_empty(), "{name}");
        fs::write(&lists, "").unwrap();
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn clean_completion_reuses_inventory_but_mid_run_edit_rejects_it() {
    let t = Scratch::new("terminal");
    let mut e = vitest(&t);
    let lists = t.0.join("lists");
    fs::write(&lists, "").unwrap();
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
    // The first Vitest run reports its snapshot file, which the walk names
    // already: the key stands, and nobody walks again (032-602).
    assert!(calls(&t).is_empty());
    assert_eq!(fs::read(&lists).unwrap(), b"");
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

/// 032-525: a run's first runtime read used to list the whole worktree again
/// before its result could be saved.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_runtime_read_rekeys_its_file_without_listing_the_others() {
    let t = Scratch::new("grown");
    let mut e = start(&t);
    t.write("data.txt", "1");
    t.write(
        "a.test.mjs",
        "import {it} from 'vitest'; import {readFileSync} from 'node:fs';
it('a',()=>{readFileSync('data.txt')});",
    );
    ready(&mut e);
    assert_eq!(calls(&t).len(), 35);
    let lists = t.0.join("lists");
    fs::write(&lists, "").unwrap();
    let row = |e: &WorktreeEngine| {
        let rows = e.status().files.into_iter();
        rows.into_iter()
            .find(|f| f.file.path == "a.test.mjs")
            .unwrap()
    };
    let before = row(&e);
    let file = std::slice::from_ref(&before.file);
    e.request_forced(file, 10000).unwrap();
    // The selected key never held data.txt, so the next one carries the result.
    let grown = result(&mut e, 0).files.remove(0);
    assert_eq!(grown.decision, Decision::Accepted);
    assert_ne!(row(&e).key, before.key);
    assert_eq!(row(&e).key, grown.key);
    assert_eq!(calls(&t), ["a.test.mjs"]);
    assert_eq!(fs::read(&lists).unwrap(), b"");
    e.request_forced(file, 10000).unwrap();
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    assert!(row(&e).current);
    t.write("data.txt", "2");
    assert!(!e.confirm_inputs(1000).unwrap());
    ready(&mut e);
    assert!(!row(&e).current);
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

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn provider_failure_cannot_publish_coverage_off_under_the_old_key() {
    let t = Scratch::new("provider");
    install(&t);
    t.write(
        "a.test.mjs",
        "import {it} from 'vitest'; it('pass',()=>{});",
    );
    t.write(
        "squeal.config.json",
        r#"{"coverage":{"enabled":true},"observe":{"runtimeInputs":false}}"#,
    );
    let mut reg = t.reg();
    let provider = t.0.join("provider.mjs");
    fs::copy(
        reg.cli.parent().unwrap().join("../coverage/provider.mjs"),
        &provider,
    )
    .unwrap();
    reg.coverage_provider = Some(provider.clone());
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    ready(&mut e);
    let old = e.status().files.remove(0);
    fs::rename(provider, t.0.join("away.mjs")).unwrap();
    e.request(std::slice::from_ref(&old.file), 10_000).unwrap();
    let failed = result(&mut e, 0);
    assert_eq!(
        (failed.end, failed.files[0].decision),
        (End::Crashed, Decision::Unknown)
    );
    assert!(!e.confirm_inputs(1000).unwrap());
    ready(&mut e);
    assert!(e.confirm_inputs(1000).unwrap());
    assert_ne!(e.status().files[0].key, old.key);
    e.request(&[old.file], 10_000).unwrap();
    let retry = result(&mut e, 0);
    ready(&mut e);
    let new = e.status().files.remove(0);
    assert_eq!(
        (retry.end, retry.files[0].decision),
        (End::Completed, Decision::Accepted)
    );
    assert!(new.current);
    assert_eq!(retry.files[0].key, new.key);
    assert_ne!(old.key, new.key);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn adapter_recreation_after_a_completed_run_revokes_reuse() {
    let t = Scratch::new("recreated");
    let mut reg = t.reg();
    let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
    let prefix = squeal_json::Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    // Change only the recheck answer. No hint or settings change should
    // be needed for the adapter's own recreation signal to force a scan.
    let wrapper = r#"
import {existsSync} from 'node:fs';
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk, ...rest) => {
    const line = String(chunk);
    if (line.startsWith(prefix) && existsSync('../drift')) {
        const frame = JSON.parse(line.slice(prefix.length));
        if (frame.r?.recreatedProjects) {
            frame.r.recreatedProjects = [''];
            return write(prefix + JSON.stringify(frame) + '\n', ...rest);
        }
    }
    return write(chunk, ...rest);
};
await import(bundle);
"#;
    fs::write(
        &reg.cli,
        format!("const bundle={bundle}, prefix={prefix};\n{wrapper}"),
    )
    .unwrap();
    let mut e = start_with(&t, reg);
    ready(&mut e);
    let file = e.status().files[0].file.clone();
    e.request_forced(std::slice::from_ref(&file), 10000)
        .unwrap();
    assert_eq!(result(&mut e, 0).end, End::Completed);
    calls(&t);
    fs::write(t.0.join("drift"), "").unwrap();
    e.request_forced(&[file], 10000).unwrap();
    assert_eq!(result(&mut e, 0).end, End::Completed);
    assert_eq!(calls(&t).len(), 35);
    e.shutdown().unwrap();
}

#[path = "discovery/deadline.rs"]
mod deadline;

#[path = "discovery/edit.rs"]
mod edit;

#[path = "discovery/kept_walks.rs"]
mod kept_walks;
#[path = "discovery/longer_extension.rs"]
mod longer_extension;
#[path = "discovery/second_edit.rs"]
mod second_edit;
#[path = "discovery/tsconfigs.rs"]
mod tsconfigs;

#[path = "discovery/busy.rs"]
pub(super) mod busy;

#[path = "discovery/busy_controls.rs"]
mod busy_controls;

#[path = "discovery/busy_yield.rs"]
mod busy_yield;

#[path = "discovery/cut_aside.rs"]
mod cut_aside;

#[path = "discovery/cut_wait.rs"]
mod cut_wait;

#[path = "discovery/early_cut.rs"]
mod early_cut;

#[path = "discovery/hint_cut.rs"]
mod hint_cut;

#[path = "discovery/busy_proving.rs"]
mod busy_proving;

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn invalidate_and_environment_can_revoke_list_reuse() {
    let t = Scratch::new("list-proof");
    let mut reg = t.reg();
    let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
    let prefix = squeal_json::Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    let wrapper = r#"
import {existsSync,readFileSync} from 'node:fs';
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk, ...rest) => {
    const line = String(chunk);
    if (line.startsWith(prefix)) {
        const mode = existsSync('../drift') ? readFileSync('../drift','utf8') : '';
        const frame = JSON.parse(line.slice(prefix.length));
        switch (frame.r?.testFile?.path) {
            case 'b1.test.mjs': delete frame.r.imports; break;
            case 'b2.test.mjs': frame.r.imports[0].dynamic = ['unknown.mjs']; break;
            case 'b3.test.mjs': frame.r.globs = []; break;
        }
        if (frame.r?.recreatedProjects && mode === 'recreate') frame.r.recreatedProjects = [''];
        if (frame.r?.recreatedProjects && mode === 'relist') frame.r.relist = true;
        if (frame.r?.[0]?.runnerVersion && mode === 'environment') frame.r[0].adapterVersion += '-new';
        return write(prefix + JSON.stringify(frame) + '\n', ...rest);
    }
    return write(chunk, ...rest);
};
await import(bundle);
"#;
    fs::write(
        &reg.cli,
        format!("const bundle={bundle}, prefix={prefix};\n{wrapper}"),
    )
    .unwrap();
    let mut e = start_with(&t, reg);
    ready(&mut e);
    calls(&t);
    for (i, mode) in ["relist", "recreate", "environment"].iter().enumerate() {
        fs::write(t.0.join("lists"), "").unwrap();
        fs::write(t.0.join("drift"), mode).unwrap();
        t.write("n.mjs", &format!("export default {};", i + 2));
        assert!(!e.confirm_inputs(1000).unwrap());
        if i == 0 {
            let files = e.pending_withdrawal().unwrap();
            assert_eq!(
                files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
                ["a.test.mjs", "b1.test.mjs", "b2.test.mjs", "b3.test.mjs"]
            );
        }
        ready(&mut e);
        assert_eq!(calls(&t).len(), 35, "{mode}");
        assert_eq!(fs::read(t.0.join("lists")).unwrap(), b"L", "{mode}");
    }
    e.shutdown().unwrap();
}

#[path = "discovery/review_late_two.rs"]
mod review_late_two;
#[path = "discovery/review_b1_two.rs"]
mod review_b1_two;
#[path = "discovery/review_multi_two.rs"]
mod review_multi_two;
