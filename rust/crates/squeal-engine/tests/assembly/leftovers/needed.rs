//! A runner that lives on for the next run can hold a process that it needs
//! again. The first run started it, so that run's end ends it too (032-990).
use super::discovery::busy::now;
use super::*;

/// A transformer's own service, started with the first file that it is given.
const SERVICE: &str = "import {spawn} from 'node:child_process';import fs from 'node:fs';
let helper;
export function transform(code) {
  if (!helper) {
    helper = spawn('/bin/sleep', ['300'], {stdio: 'ignore', detached: DETACHED});
    helper.unref();
    fs.appendFileSync('../left', helper.pid + '\\n');
  }
  if (helper.exitCode !== null || helper.signalCode !== null)
    throw new Error('The service is no longer running');
  return {code};
}
";

/// Three edits that change nothing for the tests. Each has to be right.
pub(super) fn edits_stay_right(t: &Scratch, reg: Registration, file: &str) {
    let text = fs::read_to_string(t.0.join("repo").join(file)).unwrap();
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let mut wrong = vec![];
    for n in 0..4 {
        if n > 0 {
            t.write(file, &format!("{text}// {n}\n"));
        }
        // On the real clock, so that the edit comes as one and not as a doubt
        // about every file, which starts a new worker.
        let mut batch = None;
        until(|| {
            batch = pump(&mut e, now());
            batch.is_some()
        });
        let batch = batch.unwrap();
        let states = &batch.files[0].states;
        if states.is_empty() || states.iter().any(|s| s.outcome != Outcome::Pass) {
            wrong.push((n, format!("{batch:?}")));
        }
    }
    e.shutdown().unwrap();
    assert!(wrong.is_empty(), "{wrong:?}");
}
/// The processes that ran the tests, one line for each run.
fn runners(t: &Scratch) -> Vec<String> {
    let all = fs::read_to_string(t.0.join("ran")).unwrap();
    all.lines().map(str::to_owned).collect()
}
const RAN: &str = "require('fs').appendFileSync('../ran', process.pid + '\\n');";

pub(super) fn jest_files(t: &Scratch, detached: bool) {
    let transform = "transform:{'\\\\.js$':'<rootDir>/transform.mjs'}";
    jest_project(t, transform);
    let service = SERVICE.replace("DETACHED", &detached.to_string());
    let service = service.replace("export function transform", "function process");
    t.write(
        "transform.mjs",
        &format!("{service}export default {{process}};\n"),
    );
    t.write("a.test.js", "test('works', () => {});\n");
}
fn jest_service(detached: bool) {
    let t = Scratch::new("needed-jest");
    jest_files(&t, detached);
    edits_stay_right(&t, t.reg(), "a.test.js");
    let left = left(&t);
    assert!(!left.is_empty() && !left.iter().any(|pid| alive(*pid)));
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_service_of_jests_transformer() {
    jest_service(false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_detached_service_of_jests_transformer() {
    jest_service(true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_jest_worker_that_left_nothing_runs_the_next_edit_too() {
    let t = Scratch::new("needed-warm");
    jest_project(&t, "");
    t.write("a.test.js", &format!("test('works', () => {{{RAN}}});\n"));
    edits_stay_right(&t, t.reg(), "a.test.js");
    let ran = runners(&t);
    assert_eq!(ran, vec![ran[0].clone(); 4]);
}

/// Its config, plugins and global setup live in the runner, which stays.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_service_of_vitests_plugin_and_of_its_global_setup() {
    let t = Scratch::new("needed-vitest");
    discovery::install(&t);
    let config =
        r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#;
    t.write("squeal.config.json", config);
    t.write("service.mjs", &SERVICE.replace("DETACHED", "false"));
    t.write(
        "setup.mjs",
        "import {spawn} from 'node:child_process';import fs from 'node:fs';
export function setup() {
  const child = spawn('/bin/sleep', ['300'], {stdio: 'ignore'});
  child.unref();
  fs.writeFileSync('../setup', String(child.pid));
  return () => { child.kill(); };
}
",
    );
    t.write(
        "vitest.config.mjs",
        "import {transform} from './service.mjs';
export default {plugins: [{name: 'service', transform(code, id) { if (id.endsWith('a.test.mjs')) return transform(code); }}],
test: {include: ['*.test.mjs'], pool: 'forks', globalSetup: ['setup.mjs']}};",
    );
    t.write(
        "a.test.mjs",
        &format!("{VITEST}\ntest('works', () => {{process.kill(Number(require('fs').readFileSync('../setup', 'utf8')), 0);}});\n"),
    );
    edits_stay_right(&t, t.reg(), "a.test.mjs");
    let left = left(&t);
    let _ = Command::new("/bin/kill").arg(left[0].to_string()).status();
    assert_eq!(left.len(), 1, "one runner for all edits");
}
