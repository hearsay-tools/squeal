//! 032-562: a test run starts while the hook that ends a turn reads. Pi and
//! OpenCode send that end themselves after an interrupted turn; Claude Code's
//! waiter has its own second chance (`waiter/late_end.rs`). The shipping shims
//! run in one host process beside a real daemon.
use super::{handover::killed::daemon, *};
use std::{os::unix::fs::PermissionsExt, path::Path};

/// Holds the first call after the host arms it: the daemon's read then waits
/// before its last comparison.
const GIT: &str = r#"#!/bin/sh
if /bin/rm "$0.armed" 2>/dev/null; then
    : > "$0.held"
    while [ ! -e "$0.go" ]; do /bin/sleep 0.002; done
fi
exec /usr/bin/git "$@"
"#;

fn play(harness: &str, scenario: &str) {
    let repo = repo(None, ORIGINAL);
    let dir = repo.runtime.join("seam");
    fs::create_dir(&dir).unwrap();
    let git = dir.join("git");
    fs::write(&git, GIT).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o700)).unwrap();
    let path = std::env::join_paths(
        std::iter::once(dir.clone())
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let out = repo.cli().env("PATH", &path).arg("start").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = repo
        .command("node")
        .env("PATH", &path)
        .env("SQUEAL_TEST_BIN", env!("CARGO_BIN_EXE_squeal"))
        .env("SQUEAL_TEST_GIT", &git)
        .env("SQUEAL_TEST_DAEMON", daemon(&repo).to_string())
        .arg(own.join("tests/daemon/restart/idle_end.mjs"))
        .arg(own.join("../../shims"))
        .args([harness, scenario])
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{harness}/{scenario}: {error}");
}

/// Every scenario in both hosts, side by side.
fn all(scenarios: &[&str]) {
    thread::scope(|s| {
        for harness in ["pi", "opencode"] {
            for scenario in scenarios {
                s.spawn(move || play(harness, scenario));
            }
        }
    });
}

#[test]
fn a_run_that_starts_while_the_end_reads_still_wakes_once() {
    all(&["during", "two"]);
}

#[test]
fn a_run_that_starts_beside_the_end_wakes_once() {
    all(&["before", "after"]);
}

#[test]
fn an_end_that_got_no_answer_is_sent_again_and_wakes_once() {
    all(&["lost"]);
}

#[test]
fn a_failure_that_is_fixed_first_wakes_nobody() {
    all(&["fixed", "lost-fixed"]);
}

#[test]
fn a_prompt_that_comes_first_gets_the_failure_in_its_turn() {
    all(&["prompt", "lost-prompt"]);
}
