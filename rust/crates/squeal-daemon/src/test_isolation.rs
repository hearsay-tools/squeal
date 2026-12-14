//! Immediate lifetime handoffs need a private descriptor table. A concurrent
//! libtest fork retains even a close-on-exec flock until the child execs.
//!
//! 032-264 Linux control: pause a fork before exec at seed release, Private
//! close and pair write release. With only the child holding lifetime.lock,
//! the next acquire returned WouldBlock. After exec (child still alive) it
//! succeeded immediately. A real second guard still blocked. The hosted
//! interleavings are unknown.
//!
//! 032-266: isolate tests that need a fresh lifetime lock on the same clone,
//! including implicit service drops in offline fixtures, repeated private
//! dispatch and suspend -> verdict. A paused fork reproduced WouldBlock at
//! both service -> Private and suspend -> verdict in boundary history. Scratch
//! initialization alone takes no lock. Keep single-owner and busy probes real.

use std::{
    env, fs,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// Call before fixture setup. Only the exact child continues into the test.
pub(crate) fn ran_in_child() -> bool {
    const KEY: &str = "SQUEAL_TEST_PRIVATE_HANDOFF";
    let current = thread::current();
    let name = current.name().unwrap();
    if let Some(dir) = env::var_os(KEY) {
        fs::create_dir(PathBuf::from(dir).join(name)).unwrap();
        return false;
    }

    let dir = tempfile::tempdir().unwrap();
    let pass = ["PATH", "SQUEAL_NODE", "SQUEAL_PEER_NODE"];
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", name, "--include-ignored", "--nocapture"])
        .env_clear()
        .envs(
            pass.into_iter()
                .filter_map(|k| env::var_os(k).map(|v| (k, v))),
        )
        .env(KEY, dir.path())
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{name} timed out");
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(child.wait().unwrap().success(), "{name} failed");
    // libtest reports success for an empty selection too.
    assert!(dir.path().join(name).is_dir(), "{name} did not run");
    true
}
