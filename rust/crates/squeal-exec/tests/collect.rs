//! The collector against real commands (review wave-3c B3). Each expectation is what Node 26's
//! own call gives for the same command (`NOTES.md`, "Node, measured").

#![cfg(unix)]

use std::time::{Duration, Instant};
use std::{ffi::OsStr, fs, path::Path, process::Command};

use squeal_exec::{Call, Collected, Ended, Env, Node, Policy, collect, output_text};

fn sh(script: &str) -> Vec<&OsStr> {
    vec![OsStr::new("-c"), OsStr::new(script)]
}

fn run(script: &str, policy: Policy) -> Option<String> {
    let args = sh(script);
    output_text(&Call::new("sh", &args), &policy)
}

const LONG: Duration = Duration::from_secs(10);

/// Keeps the command running after its last write. Past `maxBuffer`, `spawnSync`'s `status` is
/// the real exit: a child that already exited 0 when the read that went over came keeps 0, in
/// Node as in the collector. Node won that race in 300 of 300 runs of these commands, but tests
/// running in parallel here can lose it (5 of 60 runs). A child still running when it goes over
/// is the case Node measures: it gets `SIGTERM`, and `status` is `null`.
const STILL_RUNNING: &str = "; sleep 2";

#[test]
fn stderr_past_the_buffer_fails_exec_file_and_spawn_sync() {
    // Node: execFile errs with ERR_CHILD_PROCESS_STDIO_MAXBUFFER; spawnSync with ENOBUFS.
    let over = &format!("head -c 1048577 /dev/zero >&2; printf ok{STILL_RUNNING}");
    assert_eq!(run(over, Policy::exec_file(LONG)), None);
    assert_eq!(run(over, Policy::spawn_sync(LONG)), None);
    // At the limit both answer.
    let at = "head -c 1048576 /dev/zero >&2; printf ok";
    assert_eq!(run(at, Policy::exec_file(LONG)).as_deref(), Some("ok"));
    // execFileSync with stderr ignored never counts it.
    let ignored = Policy::exec_file_sync_stdout(LONG, 16);
    let over_then_exit = "head -c 1048577 /dev/zero >&2; printf ok";
    assert_eq!(run(over_then_exit, ignored).as_deref(), Some("ok"));
}

#[test]
fn stdout_past_the_buffer_fails() {
    let over = &format!("head -c 1048577 /dev/zero{STILL_RUNNING}");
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
    assert_eq!(got.ended, Ended::Signalled);
    assert!(got.timed_out && got.terminated);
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

/// `sh` that writes `good`, then runs until `SIGTERM`, which it answers with `on_term`.
fn until_term(on_term: &str) -> String {
    format!("trap '{on_term}' TERM; printf good; while :; do sleep 0.05; done")
}

#[test]
fn an_incomplete_sequence_at_the_end_counts_as_the_replacement_node_flushes() {
    // Review wave-3c r2 B3.1. Node's decoder flushes `E2 82` at the end as one U+FFFD (3 bytes):
    // 1,048,575 `a` and it make 1,048,578 decoded bytes, past the limit.
    let stderr = |a: u32| {
        format!("head -c {a} /dev/zero | tr '\\0' a >&2; printf '\\342\\202' >&2; printf good")
    };
    assert_eq!(run(&stderr(1_048_575), Policy::exec_file(LONG)), None);
    assert_eq!(run(&stderr(1_048_574), Policy::exec_file(LONG)), None);
    assert_eq!(
        run(&stderr(1_048_573), Policy::exec_file(LONG)).as_deref(),
        Some("good")
    );
    // stdout's end is flushed the same way.
    let stdout = "head -c 1048574 /dev/zero | tr '\\0' a; printf '\\342\\202'";
    assert_eq!(run(stdout, Policy::exec_file(LONG)).map(|s| s.len()), None);
}

#[test]
fn a_child_that_exits_0_on_sigterm_keeps_its_status_and_output() {
    // Review wave-3c r2 B3.2. Node 26 at a 200 ms timeout: execFile calls back with no error
    // and "good"; spawnSync gives status 0 (with ETIMEDOUT) and "good"; execFileSync throws.
    let short = Duration::from_millis(200);
    let script = until_term("exit 0");
    for (policy, expected) in [
        (Policy::exec_file(short), Some("good")),
        (Policy::spawn_sync(short), Some("good")),
        (Policy::exec_file_sync_stdout(short, 1024), None),
    ] {
        let started = Instant::now();
        assert_eq!(
            run(&script, policy).as_deref(),
            expected,
            "{:?}",
            policy.node
        );
        let took = started.elapsed();
        assert!(
            took < Duration::from_millis(1_500),
            "{:?} took {took:?}",
            policy.node
        );
    }
    // Another exit code after SIGTERM fails every call (execFile: `killed`, code 3).
    let three = until_term("exit 3");
    assert_eq!(run(&three, Policy::exec_file(short)), None);
    assert_eq!(run(&three, Policy::spawn_sync(short)), None);
}

#[test]
fn the_exit_after_sigterm_is_waited_for() {
    // Node waits for the exit however long it takes (1,206 ms for an exit 1 s after the
    // signal); here 400 ms after it.
    let short = Duration::from_millis(200);
    let script = until_term("sleep 0.4; exit 0");
    for policy in [Policy::exec_file(short), Policy::spawn_sync(short)] {
        let started = Instant::now();
        assert_eq!(
            run(&script, policy).as_deref(),
            Some("good"),
            "{:?}",
            policy.node
        );
        let took = started.elapsed();
        assert!(
            took >= Duration::from_millis(550),
            "{:?} took {took:?}",
            policy.node
        );
    }
}

// A single-threaded native child, not a shell whose printf and exit disagree.
// Block SIGPIPE just across the write and its receipt: even SIG_DFL can report
// -1/EPIPE before unblocking the pending signal. No signal-handler I/O.
const WRITER: &str = r#"
#include <errno.h>
#include <poll.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

int main(int argc, char **argv) {
    alarm(10);
    sigset_t term, pipe;
    sigemptyset(&term); sigaddset(&term, SIGTERM);
    sigemptyset(&pipe); sigaddset(&pipe, SIGPIPE);
    if (argc != 3 || sigprocmask(SIG_SETMASK, &term, NULL) ||
        signal(SIGPIPE, !strcmp(argv[1], "ignore") ? SIG_IGN : SIG_DFL) == SIG_ERR) return 1;
    int sig;
    if (write(1, "good", 4) != 4 || sigwait(&term, &sig) || sig != SIGTERM) return 2;
    // spawnSync signals *before* closing. Wait for the reader to go away,
    // bounded so a leaked reader still gives us the real successful write.
    struct pollfd out = {1, 0, 0};
    if (poll(&out, 1, 2000) < 0 || sigprocmask(SIG_BLOCK, &pipe, NULL)) return 3;
    errno = 0;
    ssize_t n = write(1, "late", 4);
    int error = errno;
    FILE *f = fopen(argv[2], "wx");
    if (!f || fprintf(f, "%zd %d", n, error) < 0 || fclose(f)) return 4;
    return sigprocmask(SIG_UNBLOCK, &pipe, NULL) ? 5 : 0;
}
"#;

const ORACLE: &str = r#"
const {execFile, spawnSync} = require('node:child_process');
const [policy, ms, file, ...args] = process.argv.slice(1);
const opts = {timeout: Number(ms), encoding: 'utf8'};
function report(status, signal, stdout) {
  process.stdout.write(`${status}:${signal}:${stdout}`);
}
if (policy === 'ExecFile') {
  execFile(file, args, opts, (err, stdout) => report(err ? err.code : 0, err?.signal ?? null, stdout));
} else {
  const r = spawnSync(file, args, opts);
  if (r.error?.code !== 'ETIMEDOUT') throw r.error ?? Error('no timeout');
  report(r.status, r.signal, r.stdout);
}
"#;

fn with_writer(case: &str, mode: &str, check: impl Fn(Policy, Collected, &Path, &Path)) {
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("pipe-{}-{case}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let source = dir.join("writer.c");
    let writer = dir.join("writer");
    fs::write(&source, WRITER).unwrap();
    assert!(
        Command::new("cc")
            .arg(source)
            .arg("-o")
            .arg(&writer)
            .status()
            .unwrap()
            .success()
    );
    let short = Duration::from_millis(200);
    for policy in [Policy::exec_file(short), Policy::spawn_sync(short)] {
        let receipt = dir.join(format!("{:?}", policy.node));
        let args = [OsStr::new(mode), receipt.as_os_str()];
        let got = collect(&Call::new(writer.to_str().unwrap(), &args), &policy).unwrap();
        assert!(
            got.timed_out && got.terminated && !got.overflowed,
            "{got:?}"
        );
        check(policy, got, &writer, &receipt);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn output_after_sigterm_is_not_read() {
    // Inspect the bytes directly. A failed exit can hide them from output().
    with_writer("output", "ignore", |policy, got, _, _| {
        assert_eq!(got.stdout, b"good", "{policy:?}");
    });
}

fn compare_writer(mode: &str, expected: Ended, node_status: &str) {
    with_writer(mode, mode, |policy, got, writer, receipt| {
        let node_receipt = receipt.with_extension("node");
        let oracle = Command::new(std::env::var_os("SQUEAL_NODE").unwrap_or_else(|| "node".into()))
            .args(["-e", ORACLE])
            .arg(format!("{:?}", policy.node))
            .arg(policy.timeout.as_millis().to_string())
            .arg(writer)
            .arg(mode)
            .arg(&node_receipt)
            .output()
            .unwrap();
        assert!(oracle.status.success(), "{oracle:?}");
        assert_eq!(got.ended, expected, "{mode} {policy:?}: {got:?}");
        assert_eq!(
            oracle.stdout,
            format!("{node_status}:good").as_bytes(),
            "{mode} {policy:?}: {oracle:?}"
        );
        assert_eq!(got.stdout, b"good");
        assert_eq!(
            got.output(policy.node),
            (expected == Ended::Exited(0)).then_some(b"good".as_slice())
        );
        for path in [receipt, &node_receipt] {
            let write = fs::read_to_string(path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
            assert_eq!(write, format!("-1 {}", libc::EPIPE), "{path:?}");
        }
    });
}

#[test]
fn sigpipe_default_ends_the_writer() {
    compare_writer("default", Ended::Signalled, "null:SIGPIPE");
}

#[test]
fn sigpipe_ignored_keeps_exit_zero() {
    compare_writer("ignore", Ended::Exited(0), "0:null");
}

#[test]
fn spawn_sync_past_the_buffer_keeps_an_exit_0_on_sigterm() {
    // Node 26: spawnSync gives status 0 with ENOBUFS, which `status === 0` accepts; execFile
    // errs with ERR_CHILD_PROCESS_STDIO_MAXBUFFER.
    let script = "trap 'exit 0' TERM; head -c 2000000 /dev/zero >&2; printf good; \
                  while :; do sleep 0.05; done";
    assert_eq!(run(script, Policy::spawn_sync(LONG)).as_deref(), Some(""));
    assert_eq!(run(script, Policy::exec_file(LONG)), None);
}
