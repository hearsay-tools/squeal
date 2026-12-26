//! Real 2 s hooks exit inside the host limit, counted from spawn to exit as
//! hosts and the benchmark gate count it (beta.5 R6, 032-349). The budget map
//! itself is a unit test in `src/hook/mod.rs`; these cases check one real
//! process per harness at the contention of three parallel sessions, so the
//! test's own load cannot eat the 200 ms launcher reserve. Registration and
//! owed output are checked separately from the timing.
use super::{Repo, seed};
use squeal_json::{Value, object, to_string};
use std::{
    ffi::OsStr,
    fs,
    io::Write,
    os::unix::ffi::OsStrExt,
    path::Path,
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant},
};

/// (harness, entry, event, extra payload).
type Event = (&'static str, &'static str, &'static str, Value);

/// One 2 s event per harness: the R5 overrun's PreToolUse among them.
fn representative(edit: &str) -> [Event; 3] {
    [
        (
            "claude-code",
            "pre-tool-use",
            "PreToolUse",
            object! {"tool_name" => "Edit", "tool_input" => object! {"file_path" => edit}},
        ),
        ("codex", "post-tool-use", "PostToolUse", object! {}),
        ("antigravity", "pre-invocation", "PreInvocation", object! {}),
    ]
}

#[derive(Debug)]
struct Run(String, Duration, Output);

impl Repo {
    fn run_hook(&self, (h, name, event, extra): &Event, session: &str) -> Run {
        let mut payload = if *h == "antigravity" {
            object! {
                "cwd" => ".",
                "conversationId" => session,
                "hookEventName" => *event
            }
        } else {
            object! {
                "cwd" => ".",
                "session_id" => session,
                "hook_event_name" => *event,
                "source" => "startup",
            }
        };
        if let (Value::Object(p), Value::Object(e)) = (&mut payload, extra) {
            for (k, v) in e.iter() {
                p.insert(k.clone(), v.clone());
            }
        }
        let mut command = self.cli();
        if *h == "claude-code" {
            command
                .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
                .env("SQUEAL_WAITER_TIMEOUT_MS", "50");
        }
        let began = Instant::now();
        let mut child = command
            .args(["hook", h, name])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(to_string(&payload).as_bytes()).unwrap();
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        Run(format!("{h}/{name}"), began.elapsed(), output)
    }

    /// The events at once, each in its own session, as parallel sessions are.
    fn parallel(&self, events: &[Event], tag: &str) -> Vec<Run> {
        thread::scope(|s| {
            let calls: Vec<_> = events
                .iter()
                .map(|e| s.spawn(move || self.run_hook(e, &format!("{tag}-{}", e.0))))
                .collect();
            calls.into_iter().map(|c| c.join().unwrap()).collect()
        })
    }

    fn started(&self) -> String {
        let setup = self.cli().arg("start").output().unwrap();
        assert!(setup.status.success(), "{setup:?}");
        let start = self.hook("claude-code", "session-start", "SessionStart");
        assert!(start.contains("SQUEAL · registered"), "{start}");
        daemon_pid(&self.root.join(".git"))
    }
}

/// The real daemon serving this clone (`--serve-live-inherited <common dir>`).
fn daemon_pid(common: &Path) -> String {
    let by = Instant::now() + Duration::from_secs(8);
    loop {
        for entry in fs::read_dir("/proc").unwrap().flatten() {
            let Ok(cmdline) = fs::read(entry.path().join("cmdline")) else {
                continue;
            };
            let args = cmdline.split(|b| *b == 0).collect::<Vec<_>>();
            if args.contains(&&b"--serve-live-inherited"[..])
                && args
                    .iter()
                    .any(|a| Path::new(OsStr::from_bytes(a)) == common)
            {
                return entry.file_name().to_string_lossy().into_owned();
            }
        }
        assert!(Instant::now() < by, "no daemon for {common:?}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn kill(pid: &str, signal: &str) {
    let status = Command::new("kill")
        .args([&format!("-{signal}"), pid])
        .status()
        .unwrap();
    assert!(status.success(), "kill -{signal} {pid}");
}

/// A daemon stopped between store writes: a stop inside a write would turn
/// the blocked endpoint into a busy store, a different (early, silent) case.
struct Stopped(String);
impl Stopped {
    fn new(repo: &Repo, pid: String) -> Self {
        let db = rusqlite::Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
        db.busy_timeout(Duration::ZERO).unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            kill(&pid, "STOP");
            if db.execute_batch("BEGIN IMMEDIATE; ROLLBACK;").is_ok() {
                return Self(pid);
            }
            kill(&pid, "CONT");
            assert!(Instant::now() < until, "store never free");
            thread::sleep(Duration::from_millis(20));
        }
    }
}
impl Drop for Stopped {
    fn drop(&mut self) {
        kill(&self.0, "CONT");
    }
}

#[test]
fn blocked_and_healthy_two_second_hooks_exit_inside_the_host_limit() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let pid = repo.started();
    let edit = repo.root.join("x.test.mjs");
    let events = representative(edit.to_str().unwrap());
    let long = ("codex", "session-end", "SessionEnd", object! {});
    let (blocked, long) = {
        let _stopped = Stopped::new(&repo, pid);
        thread::scope(|s| {
            let long = s.spawn(|| repo.run_hook(&long, "blocked-long"));
            (repo.parallel(&events, "blocked"), long.join().unwrap())
        })
    };
    for Run(name, took, out) in &blocked {
        // Blocked for as long as a call can wait, not an early return. Only an
        // event that can speak says why (032-902).
        let text = String::from_utf8_lossy(&out.stdout);
        let told = match name.as_str() {
            "claude-code/pre-tool-use" => text.is_empty(),
            _ => text.contains("the daemon does not answer: its process "),
        };
        let as_owed = out.status.success() && told;
        assert!(as_owed, "{name} blocked {took:?}: {out:?}");
        assert!(
            *took >= Duration::from_millis(1500),
            "{name} blocked {took:?}: {out:?}"
        );
        assert!(
            *took < Duration::from_secs(2),
            "{name} blocked {took:?}: {out:?}"
        );
    }
    // Codex's 3 s SessionEnd is not shortened to the 2 s family's budget.
    assert!(long.1 > Duration::from_millis(2500), "{long:?}");
    assert!(
        long.2.status.success() && long.2.stdout.is_empty(),
        "{long:?}"
    );

    for Run(name, took, out) in repo.parallel(&events, "healthy") {
        assert!(out.status.success(), "{name} healthy {took:?}: {out:?}");
        assert!(
            took < Duration::from_secs(2),
            "{name} healthy {took:?}: {out:?}"
        );
    }
}

#[test]
fn a_blocked_pre_tool_use_leaves_the_owed_failure_for_the_next_hook() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let pid = repo.started();
    fs::write(
        repo.root.join("x.test.mjs"),
        "import test from 'node:test'; test('edit',()=>{throw Error('intentional')});",
    )
    .unwrap();
    let db = rusqlite::Connection::open(repo.root.join(".git/squeal/store.sqlite")).unwrap();
    let until = Instant::now() + Duration::from_secs(30);
    let sql = "SELECT EXISTS(SELECT 1 FROM results WHERE outcome='fail' AND revision>0)";
    while !db.query_row(sql, [], |row| row.get::<_, bool>(0)).unwrap() {
        assert!(Instant::now() < until, "no automatic failure");
        thread::sleep(Duration::from_millis(50));
    }
    let edit = repo.root.join("x.test.mjs");
    let [pre, ..] = representative(edit.to_str().unwrap());
    let blocked = {
        let _stopped = Stopped::new(&repo, pid);
        repo.run_hook(&pre, "claude-code")
    };
    assert!(
        blocked.2.status.success() && blocked.2.stdout.is_empty(),
        "{blocked:?}"
    );
    // The killed call voted nothing: the failure is paid once, by the next batch.
    let paid = repo.hook("claude-code", "post-tool-use", "PostToolUse");
    assert!(
        paid.contains("FAIL") && paid.contains("intentional"),
        "{paid}"
    );
    let again = repo.hook("claude-code", "post-tool-use", "PostToolUse");
    assert!(!again.contains("intentional"), "{again}");
}

/// The reserve must not turn a cold start into a silent exit: the first
/// SessionStart launches the daemon, registers and says so inside 2 s.
#[test]
fn a_cold_session_start_still_registers_and_speaks_inside_the_host_limit() {
    let repo = Repo::new();
    seed(&repo.root, &repo.runtime);
    let start = ("claude-code", "session-start", "SessionStart", object! {});
    let Run(_, took, out) = repo.run_hook(&start, "claude-code");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{took:?}: {out:?}");
    assert!(text.contains("SQUEAL · registered"), "{took:?}: {out:?}");
    assert!(took < Duration::from_secs(2), "{took:?}: {text}");
    daemon_pid(&repo.root.join(".git"));
}
