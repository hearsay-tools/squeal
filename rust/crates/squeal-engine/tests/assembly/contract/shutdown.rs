//! Rule 6. A shutdown in the middle of a run that ends within its deadline
//! leaves nothing. Past the deadline it returns an error, and the reaper
//! finishes the cleanup (`drain_workers`).
use super::*;

fn a_shutdown_leaves_nothing(place: Place) {
    let (bed, pid) = Bed::hold(place);
    assert!(bed.e.control().executing && alive(pid));
    assert_eq!(bed.t.0.join("live").exists(), place == Container);
    assert_ne!(names(&bed.t), bed.temp, "the run has scratch");
    bed.shutdown(&[pid]);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_shutdown_leaves_nothing() {
    a_shutdown_leaves_nothing(Pytest);
}
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn container_shutdown_leaves_nothing() {
    a_shutdown_leaves_nothing(Container);
}
#[test]
fn process_shutdown_leaves_nothing() {
    a_shutdown_leaves_nothing(Process);
}

/// The command ignores TERM and is killed 250 ms later, after the deadline. A
/// container's cleanup that takes longer is `container::lifetime`,
/// `shutdown_retains_cleanup_past_deadline`.
#[test]
fn process_that_outlasts_the_deadline_is_reaped() {
    let (t, mut reg) = Bed::project(Process, r#"{"timeoutMs":null}"#, 1);
    reg.close_timeout = Duration::from_millis(50);
    let mut bed = Bed::start(Process, (t, reg), Seed::default());
    let pid = bed.running("b");
    let Bed { e, t, temp, .. } = bed;
    let error = e.shutdown().unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::TimedOut, "{error}");
    until(|| !alive(pid) && names(&t) == temp);
}

fn vitest_server(delay_ms: u64, detached: bool) {
    let t = Scratch::new("server");
    discovery::install(&t);
    t.write(
        "squeal.config.json",
        r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#,
    );
    t.write("a.test.mjs", "import {it} from 'vitest'; it('a',()=>{});");
    t.write(
        "vitest.config.mjs",
        "export default {test:{include:['a.test.mjs'],globalSetup:['./boot.mjs']}};",
    );
    t.write(
        "boot.mjs",
        &r#"import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {writeFileSync} from 'node:fs';
import {setTimeout as wait} from 'node:timers/promises';
export default async function() {
  const server = spawn(process.execPath, ['-e', `
    const server = require('node:net').createServer();
    server.listen(0, '127.0.0.1', () => console.log('ready'));
    setTimeout(() => process.exit(), 30000);`], {detached:DETACHED, stdio:['ignore','pipe','ignore']});
  await once(server.stdout, 'data');
  writeFileSync('../server', String(server.pid));
  return async () => {
    writeFileSync('../closing', '');
    await wait(DELAY);
    server.kill();
    await once(server, 'exit');
    writeFileSync('../closed', '');
  };
}"#
        .replace("DELAY", &delay_ms.to_string())
        .replace("DETACHED", &detached.to_string()),
    );
    let mut reg = t.reg();
    let (log, said) = std::sync::mpsc::channel();
    let log = std::sync::Mutex::new(log);
    reg.log_host =
        std::sync::Arc::new(move |line| log.lock().unwrap().send(line.to_owned()).unwrap());
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    result(&mut e, 0);
    let pid = fs::read_to_string(t.0.join("server"))
        .unwrap()
        .parse()
        .unwrap();
    assert!(alive(pid));
    let stopped = e.shutdown();
    let left = alive(pid);
    if left {
        signal(pid, "-KILL");
    }
    assert!(t.0.join("closing").exists());
    if delay_ms < 5000 {
        stopped.unwrap();
        assert!(t.0.join("closed").exists(), "teardown cut short");
        assert!(!left);
    } else {
        assert_eq!(left, stopped.is_err(), "{stopped:?}");
        let said: Vec<_> = said.try_iter().collect();
        assert_eq!(
            left,
            said.iter().any(|l| l.contains(&format!("PID {pid} "))),
            "{said:?}"
        );
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_server_two_seconds() {
    vitest_server(2000, false);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_server_three_and_a_half_seconds() {
    vitest_server(3500, false);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_server_past_deadline() {
    vitest_server(6000, false);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_server_in_another_group_past_deadline() {
    vitest_server(6000, true);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_shutdown_accepts_a_child_left_by_a_healthy_host() {
    let t = Scratch::new("sleep");
    discovery::install(&t);
    t.write(
        "squeal.config.json",
        r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#,
    );
    t.write("a.test.mjs", "import {it} from 'vitest'; it('a',()=>{});");
    t.write(
        "vitest.config.mjs",
        "export default {test:{include:['a.test.mjs'],globalSetup:['./boot.mjs']}};",
    );
    t.write(
        "boot.mjs",
        r#"import {spawn} from 'node:child_process';
import {writeFileSync} from 'node:fs';
export default function() {
  const child = spawn('/bin/sleep', ['30'], {stdio:'ignore'});
  child.unref();
  writeFileSync('../sleep', String(child.pid));
}"#,
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    result(&mut e, 0);
    let pid = fs::read_to_string(t.0.join("sleep"))
        .unwrap()
        .parse()
        .unwrap();
    assert!(alive(pid));
    let stopped = e.shutdown();
    let left = signal(pid, "-KILL");
    assert!(left, "a healthy host owns its own teardown");
    stopped.unwrap();
}
