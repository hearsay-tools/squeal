//! 032-523. A run that lists directories saves its result once the selected
//! key holds every listing it read, on this machine and on a guest.
use super::*;

const LISTS: &str = r#"import {it} from 'vitest';import fs from 'node:fs';
it('lists',{timeout:30000},async()=>{const names=fs.readdirSync('data',{recursive:RECURSIVE});
fs.writeFileSync('../entered','');
while(fs.existsSync('../gate'))await new Promise(r=>setTimeout(r,10));
if(!names.includes('sub'))throw Error(names.join())});"#;

pub(super) fn project(t: &Scratch) {
    t.write("squeal.config.json", r#"{"inputs":["data/**"],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    fs::create_dir_all(t.0.join("repo/data/sub/deep")).unwrap();
    t.write("data/one.txt", "1");
    t.write("data/sub/deep/two.txt", "2");
}

fn local(t: &Scratch, recursive: bool) -> WorktreeEngine {
    project(t);
    t.write(".gitignore", "node_modules/\n");
    fs::create_dir(t.0.join("repo/node_modules")).unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        t.0.join("repo/node_modules/vitest"),
    )
    .unwrap();
    t.write("package.json", r#"{"type":"module"}"#);
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['a.test.mjs']}};",
    );
    t.write(
        "a.test.mjs",
        &LISTS.replace("RECURSIVE", &recursive.to_string()),
    );
    WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Edit {
    Added,
    Reverted,
}

/// Change a listed directory while the second run, whose key already holds
/// it, is open. The watch clock stands still and nothing steps the engine
/// meanwhile, so only the pass at the end of the run can see the change.
pub(super) fn refuses(t: &Scratch, mut e: WorktreeEngine, dir: &str, edit: Edit) {
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Stale);
    let _ = fs::remove_file(t.0.join("entered"));
    fs::write(t.0.join("gate"), "").unwrap();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        t.0.join("entered").exists()
    });
    let key = e.status().files[0].key.clone();
    let revision = e.status().revision;
    t.write(&format!("{dir}/new.txt"), "x");
    if matches!(edit, Edit::Reverted) {
        fs::remove_file(t.0.join("repo").join(dir).join("new.txt")).unwrap();
    }
    fs::remove_file(t.0.join("gate")).unwrap();
    let batch = result(&mut e, 0);
    assert_eq!(batch.end, End::Completed);
    assert_eq!(batch.files[0].decision, Decision::Stale, "{dir} {edit:?}");
    assert!(batch.files[0].states.is_empty());
    let status = e.status();
    assert!(!status.files[0].current && status.files[0].known.is_none());
    let reverted = matches!(edit, Edit::Reverted);
    assert_eq!(status.files[0].key == key, reverted);
    assert_eq!(status.revision == revision, reverted);
    // The retry read what the key holds now.
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

/// Every decision up to the saved one, or to the third discard, after which
/// the scheduler never offers the file again.
fn decisions(e: &mut WorktreeEngine) -> Vec<Decision> {
    let mut seen = vec![];
    while seen.len() < 3 && seen.last() != Some(&Decision::Accepted) {
        seen.push(result(e, 0).files[0].decision);
    }
    seen
}

/// The first run may teach the key its listings. The next one must be kept.
pub(super) fn saves(mut e: WorktreeEngine, remote: Option<&str>) {
    let seen = decisions(&mut e);
    assert_eq!(seen, [Decision::Stale, Decision::Accepted]);
    let file = &e.status().files[0];
    assert!(file.current);
    let known = file.known.as_ref().unwrap();
    assert_eq!(known.remote.as_deref(), remote);
    assert_eq!(known.states[0].outcome, Outcome::Pass);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn local_flat_listing_is_saved() {
    let t = Scratch::new("flat");
    saves(local(&t, false), None);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn local_recursive_listing_is_saved() {
    let t = Scratch::new("recursive");
    saves(local(&t, true), None);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn local_listing_moved_during_a_quiet_run_is_refused() {
    for edit in [Edit::Added, Edit::Reverted] {
        for (recursive, dir) in [(false, "data"), (true, "data"), (true, "data/sub/deep")] {
            let t = Scratch::new("moved");
            refuses(&t, local(&t, recursive), dir, edit);
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn container_listing_is_saved() {
    let t = Scratch::new("container");
    let reg = container::docker(&t);
    project(&t);
    t.write("squeal.config.json", r#"{"jest":[{"name":"kit","config":"jest.config.js","container":"backend"}],"containers":{"backend":{"image":"demo","keyMode":"image-id"}},"inputs":["data/**"],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write(".gitignore", "node_modules/\n");
    let jest = cancel::fixture(
        &t,
        "import {installJest} from './test/helpers/jest-env.ts'; console.log(installJest(30));",
    );
    cancel::link(&t, "jest", PathBuf::from(jest).join("node_modules/jest"));
    t.write("package.json", r#"{"name":"kit","private":true}"#);
    t.write(
        "jest.config.js",
        "module.exports={testEnvironment:'node',testMatch:['<rootDir>/a.test.js']};",
    );
    t.write("a.test.js", "test('lists',()=>{const names=require('fs').readdirSync('data',{recursive:true});if(!names.includes('sub'))throw Error(names.join())});");
    container::allow(&t, true);
    let js = t.reg();
    let bin = js.env.session_node().unwrap().parent().unwrap();
    fs::write(t.0.join("js"), format!("{}\n", bin.display())).unwrap();
    let e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    saves(e, Some("container backend"));
}
