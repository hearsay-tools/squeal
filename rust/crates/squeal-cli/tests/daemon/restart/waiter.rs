//! 032-466: an attended Stop overtakes the SessionStart waiter between polls.
use super::*;
mod asleep;
mod late_end;
mod line;
mod resumed;
use squeal_daemon::{
    consumers::{self, Key},
    waiter_lock::{self, State},
};
use squeal_hooks::Harness::ClaudeCode;
use std::{
    os::unix::net::{UnixListener, UnixStream},
    process::Child,
};

struct Waiter(Option<Child>);

impl Drop for Waiter {
    fn drop(&mut self) {
        if let Some(child) = &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Waiter {
    fn start(repo: &Repo, event: &str, ms: &str) -> Self {
        Self::hook(repo, "waiter", event, ms, object! {})
    }

    fn hook(repo: &Repo, name: &str, event: &str, ms: &str, extra: Value) -> Self {
        Self::run(repo.cli(), name, event, ms, extra)
    }

    fn run(mut cli: Command, name: &str, event: &str, ms: &str, extra: Value) -> Self {
        let mut child = cli
            .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
            .env("SQUEAL_WAITER_TIMEOUT_MS", ms)
            .args(["hook", "claude-code", name])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(claude_payload(event, extra).as_bytes())
            .unwrap();
        Self(Some(child))
    }

    fn id(&self) -> u32 {
        self.0.as_ref().unwrap().id()
    }

    fn signal(&self, name: &str) {
        assert!(
            Command::new("kill")
                .args([name, &self.id().to_string()])
                .status()
                .unwrap()
                .success()
        );
    }

    // A validated registration rules out grace. Keep the child alive until
    // its main thread has parked with the waiter descriptor open. No delay
    // stands in for either Pending (holder) or contention (Stop).
    fn parked(repo: &Repo, event: &str) -> Self {
        Self::parked_for(repo, event, "15000")
    }

    fn parked_for(repo: &Repo, event: &str, ms: &str) -> Self {
        Self::start(repo, event, ms).settled(repo, event)
    }

    fn settled(mut self, repo: &Repo, event: &str) -> Self {
        let w = &mut self;
        let dir = format!("/proc/{}", w.id());
        until("parked waiter", repo, || {
            assert!(
                w.0.as_mut().unwrap().try_wait().unwrap().is_none(),
                "{event} exited before parking"
            );
            fs::read_to_string(format!("{dir}/wchan")).is_ok_and(|s| {
                // Its pause, or its sleep on the line (032-1429).
                s.contains("nanosleep") || s.contains("poll")
            }) && fs::read_dir(format!("{dir}/fd"))
                .unwrap()
                .flatten()
                .filter_map(|e| fs::read_link(e.path()).ok())
                .any(|p| {
                    p.file_name()
                        .unwrap_or_default()
                        .as_encoded_bytes()
                        .starts_with(b"waiter-")
                })
        });
        self
    }

    fn pause(&self, repo: &Repo) {
        self.signal("-STOP");
        until("stopped waiter", repo, || {
            fs::read_to_string(format!("/proc/{}/status", self.id()))
                .unwrap()
                .contains("T (stopped)")
        });
    }

    fn output(mut self) -> Output {
        self.0.take().unwrap().wait_with_output().unwrap()
    }
}

fn turn(repo: &Repo, key: &Key) -> (socket::native::Stamp, consumers::Turn) {
    let db = db(repo);
    let tx = db.unchecked_transaction().unwrap();
    let pin = key.resolve(&tx).unwrap().unwrap();
    let stamp = consumers::preflight(&tx, key, Some(&pin), ClaudeCode)
        .unwrap()
        .unwrap();
    (stamp, pin.turn(&tx).unwrap())
}

fn batch(repo: &Repo) -> Output {
    claude(
        repo,
        "post-tool-batch",
        "PostToolBatch",
        object! {"tool_calls" => vec![object! {"tool_name" => "Edit"}]},
    )
}

fn session() -> (Fixture, Scratch, Key) {
    let repo = repo(None, ORIGINAL);
    let cfg = repo.root.join("squeal.config.json");
    fs::write(
        &cfg,
        fs::read_to_string(&cfg)
            .unwrap()
            .replacen('{', r#"{"stop":{"waitMs":0},"#, 1),
    )
    .unwrap();
    register(&repo);
    saved(&repo);
    let layout = repo.ready().0;
    let key = Key::new(&worktree(&repo), "s366", "main").unwrap();
    (repo, layout, key)
}

/// Also the listener, for a second run of the same file after a restart. While
/// it lives, the second look at the new failure (032-904) waits at this gate.
fn gated(repo: &Repo, key: &Key) -> (UnixListener, UnixStream, String) {
    let initial = turn(repo, key).0;
    let runs = running(repo);
    assert!(!text(&batch(repo)).contains("intentional"));
    let (current, t) = turn(repo, key);
    assert!(
        current.generation == initial.generation
            && current.turn == initial.turn + 1
            && t.idle.is_none()
    );
    runs
}

/// The same without a hook, as when somebody else edits the file.
fn running(repo: &Repo) -> (UnixListener, UnixStream, String) {
    let path = repo.runtime.join("gate");
    let gate = UnixListener::bind(&path).unwrap();
    gate.set_nonblocking(true).unwrap();
    // In one step: an empty file between the two texts is an edit of its own,
    // and its pass comes in between.
    let next = repo.runtime.join("next");
    fs::write(
        &next,
        format!(
            r#"import test from 'node:test';
import net from 'node:net';
test('gated edit', async () => {{
  await new Promise((ok,fail) => net.connect('{}').on('end',ok).on('error',fail).resume());
  throw Error('intentional');
}});"#,
            path.display()
        ),
    )
    .unwrap();
    fs::rename(&next, repo.root.join("x.test.mjs")).unwrap();
    let mut release = None;
    until("running edit", repo, || {
        release = gate.accept().ok();
        release.is_some()
    });
    let running: String = db(repo)
        .query_row(
            "SELECT key FROM test_file_keys
             WHERE worktree_id=? AND path='x.test.mjs' AND pending='running'",
            [worktree(repo)],
            |r| r.get(0),
        )
        .unwrap();
    (gate, release.unwrap().0, running)
}

fn save(repo: &Repo, key: &Key, running: String) {
    let current = turn(repo, key).0;
    assert!(
        claude(repo, "stop", "Stop", object! {"stop_hook_active"=>false})
            .stdout
            .is_empty()
    );
    let (saved, t) = turn(repo, key);
    assert!(saved == current);
    assert_eq!(
        t.idle.unwrap().keys.unwrap(),
        [("app\0x.test.mjs".into(), Some(running.into()))]
    );
}

fn quiet(out: Output) {
    assert!(
        out.status.success() && out.stdout.is_empty() && out.stderr.is_empty(),
        "{out:?}"
    );
}

fn woke(out: Output) {
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(out.stdout.is_empty());
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(
        err.contains("gated edit") && err.contains("intentional"),
        "{err}"
    );
}

#[test]
fn stop_overtakes_the_session_start_waiter_once() {
    let (repo, layout, key) = session();
    let owner = repo.ready().1;
    let lock = || waiter_lock::state(&layout, &key).unwrap();
    assert_eq!(turn(&repo, &key).0.turn, 0);
    let a = Waiter::parked(&repo, "SessionStart");
    a.pause(&repo);
    assert_eq!(lock(), State::Held);
    // The second look at the new failure (032-904) waits at this gate: no waiter
    // waits for it.
    let (_second, gate, running) = gated(&repo, &key);
    let b = Waiter::parked(&repo, "Stop");
    let c = Waiter::parked(&repo, "Stop");
    assert_eq!(lock(), State::Held);
    save(&repo, &key, running);
    a.signal("-CONT");
    quiet(a.output());
    drop(gate);
    let (b, c) = (b.output(), c.output());
    let (winner, loser) = if b.status.success() { (c, b) } else { (b, c) };
    woke(winner);
    quiet(loser);
    assert_eq!(lock(), State::Free);
    assert_eq!(repo.ready().1.incarnation, owner.incarnation);
    assert!(!text(&batch(&repo)).contains("intentional"));
}

#[test]
fn rejected_stderr_never_rearms_a_same_turn_loser() {
    let (repo, layout, key) = session();
    let (_second, gate, running) = gated(&repo, &key);
    save(&repo, &key, running);
    let before = turn(&repo, &key);
    let mut a = Waiter::parked(&repo, "Stop");
    a.pause(&repo);
    drop(a.0.as_mut().unwrap().stderr.take());
    let b = Waiter::parked(&repo, "Stop");
    drop(gate);
    a.signal("-CONT");
    assert_eq!(a.output().status.code(), Some(2));
    quiet(b.output());
    assert_eq!(waiter_lock::state(&layout, &key).unwrap(), State::Free);
    assert!(turn(&repo, &key) == before);
    // Only an explicit later invocation may take the still-owed failure.
    woke(Waiter::start(&repo, "Stop", "3000").output());
}

#[test]
fn death_before_poll_and_cancel_does_not_authorize_a_contender() {
    let (repo, layout, key) = session();
    let (_second, gate, running) = gated(&repo, &key);
    save(&repo, &key, running);
    let a = Waiter::parked(&repo, "Stop");
    a.pause(&repo);
    let b = Waiter::parked(&repo, "Stop");
    a.signal("-KILL");
    assert!(!a.output().status.success());
    quiet(b.output());
    assert_eq!(waiter_lock::state(&layout, &key).unwrap(), State::Free);
    drop(gate);
}

#[test]
fn contender_cannot_follow_a_prompt_or_reopened_generation() {
    for reopen in [false, true] {
        let (repo, layout, key) = session();
        let a = Waiter::parked(&repo, "SessionStart");
        a.pause(&repo);
        batch(&repo);
        let initial = turn(&repo, &key).0;
        assert_eq!(initial.turn, 1);
        let b = Waiter::parked(&repo, "Stop");
        if reopen {
            claude(&repo, "session-end", "SessionEnd", object! {});
            register(&repo);
            batch(&repo);
            let next = turn(&repo, &key).0;
            assert!(next.generation != initial.generation && next.turn == initial.turn);
        } else {
            claude(&repo, "user-prompt-submit", "UserPromptSubmit", object! {});
            assert_eq!(turn(&repo, &key).0.turn, 2);
        }
        a.signal("-CONT");
        quiet(a.output());
        quiet(b.output());
        assert_eq!(waiter_lock::state(&layout, &key).unwrap(), State::Free);
    }
}

#[test]
fn expired_stop_leaves_no_waiter_and_departure_removes_the_notice() {
    let (repo, layout, key) = session();
    let a = Waiter::parked(&repo, "SessionStart");
    a.pause(&repo);
    batch(&repo);
    quiet(Waiter::start(&repo, "Stop", "100").output());
    assert_eq!(waiter_lock::state(&layout, &key).unwrap(), State::Held);
    a.signal("-CONT");
    quiet(a.output());
    let notices = || {
        fs::read_dir(layout.socket().unwrap().parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|ext| ext == "notice"))
            .count()
    };
    assert_eq!(waiter_lock::state(&layout, &key).unwrap(), State::Free);
    assert_eq!(notices(), 1);
    claude(&repo, "session-end", "SessionEnd", object! {});
    assert_eq!(waiter_lock::state(&layout, &key).unwrap(), State::Absent);
    assert_eq!(notices(), 0);
}
