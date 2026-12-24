//! K8: cut a live, partially run file. A lost host is not a cancellation.
use super::*;
use squeal_engine::{assembly::CancelCause, outcomes::Check};
use squeal_json::Value;
use std::os::unix::fs::symlink;

fn project(settings: Value) -> Scratch {
    let t = Scratch::new("cancel");
    configure(&t, settings);
    t
}
fn configure(t: &Scratch, settings: Value) {
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    let mut policy = settings.as_object().unwrap().clone();
    policy.insert("baseline", object! {"onStart"=>"lookup-then-run-missing"});
    policy.insert("coverage", object! {"enabled"=>false});
    policy.insert("observe", object! {"runtimeInputs"=>true});
    policy.insert("runner", object! {"timeoutMs"=>120_000});
    t.write("squeal.config.json", &Value::Object(policy).to_string());
    t.write(
        ".gitignore",
        "node_modules/\nholds.started\n__pycache__/\n.pytest_cache/\n",
    );
}

fn held(t: &Scratch, cause: CancelCause, path: &str, replacement: &str) -> ResultBatch {
    held_on(t, cause, path, replacement, None)
}

fn held_on(
    t: &Scratch,
    cause: CancelCause,
    path: &str,
    replacement: &str,
    routed: Option<&str>,
) -> ResultBatch {
    let mut engine = terminal::start_kit(t, t.reg(), routed);
    assert!(!engine.cancel_with(cause).unwrap());
    let start = Instant::now();
    let marker = t.0.join("repo/holds.started");
    assert!(!marker.exists());
    while !marker.exists() {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "{:?}",
            engine.status()
        );
        let early = pump(&mut engine, start.elapsed().as_millis() as u64);
        assert!(early.is_none(), "ended before marker: {early:?}");
        assert!(engine.control().problem.is_none(), "{:?}", engine.status());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(engine.control().executing);
    let cut = Instant::now();
    assert!(engine.cancel_with(cause).unwrap());
    assert!(!engine.cancel_with(CancelCause::Stop).unwrap());
    assert!(cut.elapsed() < Duration::from_secs(1));
    let run = terminal::finish(&mut engine, start, cut);
    let cancelled = &run.committed;
    assert_eq!(cancelled.end, End::Cancelled, "{cancelled:?}");
    assert_eq!(cancelled.files.len(), 1);
    let file = &cancelled.files[0];
    assert_eq!(run.end(), Some("completed"));
    assert_eq!(run.delivered, Some(cause));
    assert!(!run.file(&file.file).unwrap().completed);
    assert_eq!(file.file.path, path);
    assert_eq!(file.decision, Decision::Cancelled, "{cancelled:?}");
    assert!(file.states.is_empty() && file.failures.is_empty() && file.transitions.is_empty());
    let status = engine.status();
    assert!(
        status.last_loss.is_none() && !status.files[0].current && status.files[0].known.is_none(),
        "{status:?}"
    );
    t.write(path, replacement);
    engine.reconcile();
    let mut batch = next(&mut engine, start);
    // Jest first observes its snapshot path on a whole run. The old key
    // must not publish that pass. Wait for the engine's re-keyed dispatch.
    if path == "cut.test.js" {
        assert_eq!(batch.end, End::Completed, "{batch:?}");
        assert_eq!(batch.files[0].decision, Decision::Stale, "{batch:?}");
        assert!(batch.files[0].states.is_empty());
        let key = engine.status().files[0].key.clone();
        assert_ne!(key, batch.files[0].key);
        batch = next(&mut engine, start);
        assert_eq!(batch.files[0].key, key);
    }
    assert_eq!(batch.end, End::Completed, "{batch:?}");
    let file = &batch.files[0];
    let recovered = engine.take_kit_run().unwrap();
    assert_eq!(recovered.end(), Some("completed"));
    assert_eq!(recovered.delivered, None);
    assert!(recovered.file(&file.file).unwrap().completed);
    assert_eq!(file.file.path, path);
    assert_eq!(
        file.decision,
        Decision::Accepted,
        "{batch:?} {:?}",
        engine.status()
    );
    let name = if path.ends_with(".py") {
        "test_cut"
    } else {
        "cut"
    };
    assert!(
        file.states
            .iter()
            .any(|s| s.check == Check::Test(name.into())),
        "{batch:?}"
    );
    assert!(file.states.iter().all(|s| s.outcome == Outcome::Pass));
    assert!(engine.status().files[0].current);
    engine.shutdown().unwrap();
    run.committed
}

fn next(engine: &mut WorktreeEngine, start: Instant) -> ResultBatch {
    let mut batch = None;
    until(|| {
        batch = pump(engine, start.elapsed().as_millis() as u64);
        assert!(engine.control().problem.is_none(), "{:?}", engine.status());
        batch.is_some()
    });
    batch.unwrap()
}

pub(super) fn link(t: &Scratch, module: &str, path: PathBuf) {
    let modules = t.0.join("repo/node_modules");
    fs::create_dir(&modules).unwrap();
    symlink(path.canonicalize().unwrap(), modules.join(module)).unwrap();
}

fn vitest(cause: CancelCause, fails: bool) {
    let t = project(object! {});
    link(
        &t,
        "vitest",
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest").into(),
    );
    t.write(
        "package.json",
        r#"{"name":"kit","private":true,"type":"module"}"#,
    );
    t.write(
        "vitest.config.ts",
        "export default { test: { include: ['cut.test.ts'] } };",
    );
    let (test, cleanup) = if fails {
        (
            "it.fails",
            "afterEach(ctx => { if (ctx.signal.aborted) throw new Error('cleanup aborted'); });",
        )
    } else {
        ("it", "")
    };
    t.write(
        "cut.test.ts",
        &format!(
            r#"import {{writeFileSync}} from 'node:fs';
import {{afterEach, it}} from 'vitest';
it('cut', () => {{}});
{test}('holds', {{ timeout: 600_000 }}, async () => {{
    writeFileSync(new URL('./holds.started', import.meta.url), '');
    await new Promise(done => setTimeout(done, 600_000));
}});
{cleanup}"#
        ),
    );
    let batch = held(
        &t,
        cause,
        "cut.test.ts",
        "import {it} from 'vitest'; it('cut', () => {});",
    );
    let expected = match cause {
        CancelCause::Stop => "run cancelled: squeal stop",
        CancelCause::StepDown => "run cancelled: the daemon stepped down for newer hooks",
        CancelCause::Backlog => "run cancelled: an edit arrived during a backlog tier",
        CancelCause::Supersession => {
            "run cancelled: the revisions during it changed an input of every file that had not ended"
        }
        CancelCause::Yield => {
            "run cancelled: it yielded to an edit's work, a promoted file or a runner part waiting for it"
        }
    };
    assert_eq!(batch.failure, Some(expected.into()));
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_yield() {
    vitest(CancelCause::Yield, false);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_stop() {
    vitest(CancelCause::Stop, false);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_step_down() {
    vitest(CancelCause::StepDown, false);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_fails_step_down() {
    vitest(CancelCause::StepDown, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn node_test_stop() {
    let t = project(
        object! {"nodeTest"=>array![object!{"name"=>"kit","include"=>array!["cut.test.mjs"]}]},
    );
    t.write(
        "cut.test.mjs",
        r#"import test from 'node:test';
import {writeFileSync} from 'node:fs';
test('cut', () => {});
test('holds', async () => {
    writeFileSync(new URL('./holds.started', import.meta.url), '');
    await new Promise(done => setTimeout(done, 600_000));
});"#,
    );
    held(
        &t,
        CancelCause::Stop,
        "cut.test.mjs",
        "import test from 'node:test'; test('cut', () => {});",
    );
}

// Reuse the kit's pinned installs, rooted in scratch and removed with it.
pub(super) fn fixture(t: &Scratch, script: &str) -> String {
    let out = Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
        .env("TMPDIR", t.0.join("tmp"))
        .args(["--import", "tsx", "--input-type=module", "-e", script])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().into()
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn jest_stop() {
    let t = project(object! {"jest"=>array![object!{"name"=>"kit","config"=>"jest.config.js"}]});
    let root = fixture(
        &t,
        "import {installJest} from './test/helpers/jest-env.ts'; console.log(installJest(30));",
    );
    link(&t, "jest", PathBuf::from(root).join("node_modules/jest"));
    t.write("package.json", r#"{"name":"kit","private":true}"#);
    t.write(
        "jest.config.js",
        "module.exports = { testEnvironment: 'node', testMatch: ['<rootDir>/cut.test.js'] };",
    );
    t.write(
        "cut.test.js",
        r#"test('cut', () => {});
test('holds', async () => {
    require('fs').writeFileSync(require('path').join(__dirname, 'holds.started'), '');
    await new Promise(done => setTimeout(done, 600_000));
}, 700_000);"#,
    );
    held(
        &t,
        CancelCause::Stop,
        "cut.test.js",
        "test('cut', () => {});",
    );
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_stop() {
    pytest(None);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn routed_pytest_stop() {
    pytest(Some("pytest"));
}

fn pytest(routed: Option<&str>) {
    let t = Scratch::new("pytest");
    let python = fixture(
        &t,
        r#"import {syncFixture} from './test/helpers/pytest-env.ts';
const result = syncFixture('test/keys/validity/python', '3.13');
if (!result.ok) throw new Error(result.reason);
console.log(result.env.python);"#,
    );
    configure(
        &t,
        object! {"pytest"=>array![object!{"name"=>"kit","python"=>python,"include"=>array!["test_cut.py"]}]},
    );
    t.write(
        "test_cut.py",
        r#"from pathlib import Path
import time
def test_cut(): pass
def test_holds():
    Path(__file__).with_name('holds.started').write_text('')
    time.sleep(600)
"#,
    );
    held_on(
        &t,
        CancelCause::Stop,
        "test_cut.py",
        "def test_cut(): pass\n",
        routed,
    );
}

#[path = "cancel/terminal.rs"]
mod terminal;

#[path = "cancel/routed.rs"]
pub(crate) mod routed;

#[path = "cancel/deadline.rs"]
mod deadline;
