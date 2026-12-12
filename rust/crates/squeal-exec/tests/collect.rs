//! The collector against real commands (review wave-3c B3). Each expectation is what Node 26's
//! own call gives for the same command (`NOTES.md`, "Node, measured").

#![cfg(unix)]

use std::ffi::OsStr;
use std::time::{Duration, Instant};

use squeal_exec::{Call, Ended, Env, Node, Policy, collect, output_text};

fn sh(script: &str) -> Vec<&OsStr> {
    vec![OsStr::new("-c"), OsStr::new(script)]
}

fn run(script: &str, policy: Policy) -> Option<String> {
    let args = sh(script);
    output_text(&Call::new("sh", &args), &policy)
}

const LONG: Duration = Duration::from_secs(10);

#[test]
fn stderr_past_the_buffer_fails_exec_file_and_spawn_sync() {
    // Node: execFile errs with ERR_CHILD_PROCESS_STDIO_MAXBUFFER; spawnSync with ENOBUFS.
    let over = "head -c 1048577 /dev/zero >&2; printf ok";
    assert_eq!(run(over, Policy::exec_file(LONG)), None);
    assert_eq!(run(over, Policy::spawn_sync(LONG)), None);
    // At the limit both answer.
    let at = "head -c 1048576 /dev/zero >&2; printf ok";
    assert_eq!(run(at, Policy::exec_file(LONG)).as_deref(), Some("ok"));
    // execFileSync with stderr ignored never counts it.
    let ignored = Policy::exec_file_sync_stdout(LONG, 16);
    assert_eq!(run(over, ignored).as_deref(), Some("ok"));
}

#[test]
fn stdout_past_the_buffer_fails() {
    let over = "head -c 1048577 /dev/zero";
    let len = |policy| run(over, policy).map(|s| s.len());
    assert_eq!(len(Policy::exec_file(LONG)), None);
    assert_eq!(len(Policy::spawn_sync(LONG)), None);
    let at = "head -c 1048576 /dev/zero";
    assert_eq!(
        run(at, Policy::exec_file(LONG)).map(|s| s.len()),
        Some(1_048_576)
    );
    assert_eq!(
        run(at, Policy::spawn_sync(LONG)).map(|s| s.len()),
        Some(1_048_576)
    );
}

#[test]
fn the_limit_is_counted_as_each_node_call_counts_it() {
    // spawnSync counts stdout and stderr together; execFile each on its own.
    let halves = "head -c 600000 /dev/zero; head -c 600000 /dev/zero >&2";
    assert_eq!(run(halves, Policy::spawn_sync(LONG)).map(|s| s.len()), None);
    assert_eq!(
        run(halves, Policy::exec_file(LONG)).map(|s| s.len()),
        Some(600_000)
    );
    // execFile with utf8 counts the decoded text: two invalid bytes are 6 bytes of U+FFFD.
    let invalid = "printf '\\377\\377'";
    let small = |max| Policy {
        max_buffer: max,
        ..Policy::exec_file(LONG)
    };
    assert_eq!(run(invalid, small(4)), None);
    assert_eq!(run(invalid, small(6)).as_deref(), Some("\u{FFFD}\u{FFFD}"));
    let raw = Policy {
        max_buffer: 2,
        ..Policy::spawn_sync(LONG)
    };
    assert_eq!(run(invalid, raw).as_deref(), Some("\u{FFFD}\u{FFFD}"));
}

#[test]
fn a_grandchild_holding_stdout_does_not_hold_the_deadline() {
    let held = "sleep 3 & printf good";
    let short = Duration::from_millis(200);
    for (policy, expected) in [
        // Node: execFile calls back at the timeout with no error and "good".
        (Policy::exec_file(short), Some("good")),
        // spawnSync: status 0 (with ETIMEDOUT), stdout "good".
        (Policy::spawn_sync(short), Some("good")),
        // execFileSync throws ETIMEDOUT.
        (Policy::exec_file_sync_stdout(short, 1024), None),
    ] {
        let started = Instant::now();
        assert_eq!(run(held, policy).as_deref(), expected, "{:?}", policy.node);
        let took = started.elapsed();
        assert!(
            took < Duration::from_millis(1_500),
            "{:?} took {took:?}",
            policy.node
        );
    }
}

#[test]
fn a_command_still_running_at_the_deadline_is_killed() {
    let args = sh("sleep 5; printf late");
    let call = Call::new("sh", &args);
    let started = Instant::now();
    let got = collect(&call, &Policy::exec_file(Duration::from_millis(200))).unwrap();
    assert!(started.elapsed() < Duration::from_millis(1_500));
    assert_eq!(got.ended, Ended::Killed);
    assert!(got.timed_out);
    for node in [Node::ExecFile, Node::ExecFileSync, Node::SpawnSyncStatus] {
        assert_eq!(got.output(node), None);
    }
}

#[test]
fn a_failing_or_missing_command_has_no_output() {
    assert_eq!(run("printf x; exit 3", Policy::exec_file(LONG)), None);
    assert_eq!(run("printf x; exit 3", Policy::spawn_sync(LONG)), None);
    assert_eq!(run("kill -9 $$", Policy::exec_file(LONG)), None);
    let none: [&OsStr; 0] = [];
    let missing = Call::new("squeal-no-such-command", &none);
    assert!(collect(&missing, &Policy::exec_file(LONG)).is_err());
}

#[test]
fn argv_and_environment_pass_exactly_without_a_shell() {
    let args = [
        OsStr::new("%s|%s|%s"),
        OsStr::new("a b"),
        OsStr::new("$HOME;x"),
        OsStr::new("*"),
    ];
    let call = Call::new("printf", &args);
    assert_eq!(
        output_text(&call, &Policy::exec_file(LONG)).as_deref(),
        Some("a b|$HOME;x|*")
    );
    let script =
        sh("printf '%s|%s|%s' \"$SQUEAL_EXEC_SET\" \"${SQUEAL_EXEC_GONE-unset}\" \"$PWD\"");
    let dir = std::env::temp_dir();
    let set = [("SQUEAL_EXEC_SET", "1 2"), ("SQUEAL_EXEC_GONE", "here")];
    let call = Call {
        cwd: Some(&dir),
        env: Env::Inherit {
            set: &set,
            remove: &["SQUEAL_EXEC_GONE"],
        },
        ..Call::new("sh", &script)
    };
    let pwd = dir.canonicalize().unwrap();
    let got = output_text(&call, &Policy::spawn_sync(LONG)).unwrap();
    let (vars, at) = got.rsplit_once('|').unwrap();
    assert_eq!(vars, "1 2|unset");
    assert_eq!(std::path::Path::new(at).canonicalize().unwrap(), pwd);
    let exact = [(OsStr::new("ONLY"), OsStr::new("this"))];
    let env = sh("printf '%s|%s' \"$ONLY\" \"${HOME-none}\"");
    let call = Call {
        env: Env::Exact(&exact),
        ..Call::new("/bin/sh", &env)
    };
    assert_eq!(
        output_text(&call, &Policy::exec_file(LONG)).as_deref(),
        Some("this|none")
    );
}
