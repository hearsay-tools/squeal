//! What a test starts and does not end is ended with its run (032-990). The
//! next run would talk to it otherwise, and it answers with the old source.
#![cfg(target_os = "linux")]
use super::*;
use std::process::{Child, Stdio};

#[path = "leftovers/container.rs"]
mod container;
#[path = "leftovers/needed.rs"]
mod needed;

const MARK: &str = "SQUEAL_DAEMON_CHILD";
/// Starts a process and says its pid, then a later test of the same file needs it.
fn js(head: &str, detached: bool, between: &str) -> String {
    format!(
        r#"{head}
const fs = require('fs'), {{spawn}} = require('child_process');
test('starts', async () => {{
  const child = spawn('/bin/sleep', ['300'], {{stdio: 'ignore', detached: {detached}}});
  child.unref();
  fs.appendFileSync('../left', child.pid + '\n');
  {between}
}});
test('later', () => {{
  const pid = fs.readFileSync('../left', 'utf8').trim().split('\n').pop();
  process.kill(Number(pid), 0);
}});
"#
    )
}
const NODE: &str = "import test from 'node:test';import {createRequire} from 'node:module';const require=createRequire(import.meta.url);";
const VITEST: &str = "import {test} from 'vitest';import {createRequire} from 'node:module';const require=createRequire(import.meta.url);";

fn alive(pid: i32) -> bool {
    fs::read_to_string(format!("/proc/{pid}/stat"))
        .is_ok_and(|stat| !stat[stat.rfind(')').unwrap()..].starts_with(") Z"))
}
fn left(t: &Scratch) -> Vec<i32> {
    let all = fs::read_to_string(t.0.join("left")).unwrap_or_default();
    all.lines().map(|pid| pid.parse().unwrap()).collect()
}
struct Sleep(Child);
impl Sleep {
    fn new(mark: Option<String>) -> Self {
        let mut c = Command::new("/bin/sleep");
        c.arg("300").env_clear().stdin(Stdio::null());
        c.envs(mark.map(|m| (MARK, m)));
        Self(c.spawn().unwrap())
    }
    fn runs(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }
}
impl Drop for Sleep {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
/// The pid and the start of a process, as a daemon's mark names them.
fn daemon(pid: u32) -> String {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap();
    let fields = &stat[stat.rfind(')').unwrap() + 2..];
    format!("native-{pid}-{}", fields.split(' ').nth(19).unwrap())
}
fn tree(t: &Scratch) -> String {
    squeal_keys::files::worktree_id(t.0.join("repo").to_str().unwrap())
}
/// Processes that belong to nobody here: the user's own, one of the stable's
/// daemons, one of another worktree of this daemon, and one of another run.
fn foreign(t: &Scratch) -> Vec<Sleep> {
    let own = daemon(std::process::id());
    let marks = [
        None,
        Some("0b7a43f2-token:vitest".to_owned()),
        Some(format!("{own}-0123456789abcdef.1:vitest")),
        Some(format!("{own}-{}:node-test#another-1", tree(t))),
    ];
    marks.into_iter().map(Sleep::new).collect()
}
fn ends_with_its_run(t: &Scratch, reg: Registration) {
    let e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    ends_with_a_run_of(t, e);
}
fn ends_with_a_run_of(t: &Scratch, mut e: WorktreeEngine) {
    let mut others = foreign(t);
    let batch = result(&mut e, 0);
    let states = &batch.files[0].states;
    let passed = states.iter().all(|s| s.outcome == Outcome::Pass);
    let pids = left(t);
    let alive: Vec<_> = pids.iter().copied().filter(|&p| alive(p)).collect();
    for pid in &alive {
        let _ = Command::new("/bin/kill").arg(pid.to_string()).status();
    }
    assert!(passed && states.len() >= 2, "{batch:?}");
    assert_eq!((pids.len(), alive), (1, vec![]), "left running");
    assert!(
        others.iter_mut().all(Sleep::runs),
        "ended what is not its own"
    );
    e.shutdown().unwrap();
}

fn node(detached: bool) {
    let t = Scratch::new("left-node");
    t.write("a.test.mjs", &js(NODE, detached, ""));
    ends_with_its_run(&t, t.reg());
}
fn vitest(detached: bool, pool: &str) {
    let t = Scratch::new("left-vitest");
    discovery::install(&t);
    let config =
        r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#;
    t.write("squeal.config.json", config);
    t.write(
        "vitest.config.mjs",
        &format!("export default {{test:{{include:['*.test.mjs'],pool:'{pool}'}}}};"),
    );
    t.write("a.test.mjs", &js(VITEST, detached, ""));
    ends_with_its_run(&t, t.reg());
}
fn jest_project(t: &Scratch, more: &str) {
    let config = r#"{"jest":[{"name":"kit","config":"jest.config.js"}],"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#;
    t.write("squeal.config.json", config);
    t.write(".gitignore", "node_modules/\n");
    let script =
        "import {installJest} from './test/helpers/jest-env.ts'; console.log(installJest(30));";
    let jest = cancel::fixture(t, script);
    cancel::link(t, "jest", PathBuf::from(jest).join("node_modules/jest"));
    t.write("package.json", r#"{"name":"kit","private":true}"#);
    let config = format!(
        "module.exports={{testEnvironment:'node',testMatch:['<rootDir>/*.test.js'],{more}}};"
    );
    t.write("jest.config.js", &config);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
}
fn jest_files(t: &Scratch, detached: bool) {
    jest_project(t, "");
    t.write("a.test.js", &js("", detached, ""));
}
fn jest(detached: bool) {
    let t = Scratch::new("left-jest");
    jest_files(&t, detached);
    ends_with_its_run(&t, t.reg());
}
fn pytest_file(t: &Scratch, detached: bool) {
    let detached = if detached { "True" } else { "False" };
    t.write(
        "test_sample.py",
        &format!(
            "import os, subprocess\n\
def test_starts():\n    p = subprocess.Popen(['/bin/sleep', '300'], start_new_session={detached})\n    open('../left', 'a').write(f'{{p.pid}}\\n')\n\
def test_later():\n    os.kill(int(open('../left').read().split()[-1]), 0)\n"
        ),
    );
}
fn pytest(detached: bool) {
    let t = Scratch::new("left-pytest");
    python::python(&t);
    pytest_file(&t, detached);
    ends_with_its_run(&t, native::registration(&t));
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_child_of_node_test() {
    node(false);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_detached_child_of_node_test() {
    node(true);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_child_of_vitest() {
    vitest(false, "forks");
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_detached_child_of_vitest_in_a_thread() {
    vitest(true, "threads");
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_child_of_jest() {
    jest(false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_detached_child_of_jest() {
    jest(true);
}
#[test]
fn a_child_of_pytest() {
    pytest(false);
}
#[test]
fn a_detached_child_of_pytest() {
    pytest(true);
}

/// Its remote machine cannot be reached, so the tests run here.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_child_of_a_run_that_came_back_from_a_remote_machine() {
    let t = Scratch::new("left-routed");
    t.write("a.test.mjs", &js(NODE, true, ""));
    let e = remote::offline(&t, "local");
    e.wake_remote(true).unwrap();
    ends_with_a_run_of(&t, e);
}

/// The runner dies in the middle of the run, once.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_child_of_a_run_whose_runner_died() {
    let t = Scratch::new("left-crash");
    let kill = "if (!fs.existsSync('../once')) { fs.writeFileSync('../once', ''); process.kill(process.ppid, 'SIGKILL'); await new Promise(r => setTimeout(r, 5000)); }";
    discovery::install(&t);
    let config =
        r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#;
    t.write("squeal.config.json", config);
    t.write(
        "vitest.config.mjs",
        "export default {test:{include:['*.test.mjs'],pool:'forks'}};",
    );
    t.write("a.test.mjs", &js(VITEST, true, kill));
    let mut others = foreign(&t);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        !left(&t).is_empty()
    });
    // The loss itself ends it. Nothing has to run here again.
    until(|| {
        pump(&mut e, 0);
        !alive(left(&t)[0])
    });
    e.shutdown().unwrap();
    assert!(others.iter_mut().all(Sleep::runs));
}

/// The run is cut in the middle, and its test ends only by that.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_child_of_a_cancelled_run() {
    let t = Scratch::new("left-cancel");
    let wait = "await new Promise(r => setTimeout(r, 60000));";
    t.write("a.test.mjs", &js(NODE, true, wait));
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        !left(&t).is_empty()
    });
    e.cancel().unwrap();
    until(|| pump(&mut e, 0).is_some());
    let running = alive(left(&t)[0]);
    e.shutdown().unwrap();
    assert!(!running && !alive(left(&t)[0]), "left running");
}

/// A daemon that was killed ended nothing. The next one of the same worktree
/// does, before its first run.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_child_of_a_killed_daemon() {
    let t = Scratch::new("left-killed");
    let gone = {
        let mut dead = Sleep::new(None);
        let name = daemon(dead.0.id());
        dead.0.kill().unwrap();
        dead.0.wait().unwrap();
        name
    };
    let tree = tree(&t);
    let mut stays = foreign(&t);
    stays.push(Sleep::new(Some(format!(
        "{gone}-0123456789abcdef.1:vitest"
    ))));
    let mut other = Sleep::new(None);
    let live = daemon(other.0.id());
    stays.push(Sleep::new(Some(format!("{live}-{tree}.1:vitest"))));
    let mut ends = Sleep::new(Some(format!("{gone}-{tree}.1:vitest")));
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    assert!(!ends.runs(), "of a daemon that is gone");
    assert!(stays.iter_mut().all(Sleep::runs) && other.runs());
    e.shutdown().unwrap();
}
