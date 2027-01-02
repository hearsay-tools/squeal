//! 032-398: an armed idle waiter outlives its daemon. The agent's turn ends
//! while a gated test runs, then the daemon stops, dies or drops only this
//! root. After an explicit start the test runs again and fails, and the same
//! waiter process tells it once. No hook runs in between unless a case says so.
mod pressure;
use super::super::handover::{killed::kill, start};
use super::*;
use std::path::{Path, PathBuf};

pub(super) const LONG: &str = "60000";

/// An idle session with its waiter armed over a running, gated test.
pub(super) struct Idle {
    pub(super) repo: Fixture,
    pub(super) layout: Scratch,
    pub(super) key: Key,
    pub(super) listener: UnixListener,
    pub(super) gate: Option<UnixStream>,
    pub(super) waiter: Waiter,
}

impl Idle {
    fn new(ms: &str) -> Self {
        let (repo, layout, key) = session();
        let (listener, gate, running) = gated(&repo, &key);
        save(&repo, &key, running);
        let waiter = Waiter::parked_for(&repo, "Stop", ms);
        Self {
            repo,
            layout,
            key,
            listener,
            gate: Some(gate),
            waiter,
        }
    }

    pub(super) fn lock(&self) -> State {
        waiter_lock::state(&self.layout, &self.key).unwrap()
    }

    /// The same file running again, on the engine that replaced the first.
    pub(super) fn rerun(&mut self) {
        let mut next = None;
        until("rerun after start", &self.repo, || {
            next = self.listener.accept().ok().map(|(gate, _)| gate);
            next.is_some()
        });
        self.gate = next;
    }

    /// Release the failure: one wake, then nothing at the next boundaries.
    pub(super) fn wakes_once(&mut self) {
        self.rerun();
        assert!(alive(&mut self.waiter), "left before the result");
        assert_eq!(self.lock(), State::Held);
        self.gate = None;
        woke(self.woken());
        assert_eq!(self.lock(), State::Free);
        self.told_no_more();
    }

    pub(super) fn told_no_more(&self) {
        for _ in 0..3 {
            assert!(!text(&batch(&self.repo)).contains("intentional"));
        }
    }
}

pub(super) fn alive(w: &mut Waiter) -> bool {
    w.0.as_mut().unwrap().try_wait().unwrap().is_none()
}

/// Its output, or a panic naming a waiter still there long after its news.
pub(super) fn finish(w: &mut Waiter) -> Output {
    let by = Instant::now() + Duration::from_secs(20);
    while alive(w) {
        assert!(Instant::now() < by, "waiter still waiting");
        thread::sleep(Duration::from_millis(20));
    }
    w.0.take().unwrap().wait_with_output().unwrap()
}

fn pong(repo: &Repo) -> socket::Pong {
    let layout = Scratch::open_live_in(&repo.root, Some(repo.runtime.clone())).unwrap();
    socket::ping(&layout, Instant::now() + Duration::from_secs(2)).unwrap()
}

fn prompt(repo: &Repo) {
    let out = claude(repo, "user-prompt-submit", "UserPromptSubmit", object! {});
    assert!(!text(&out).contains("intentional"), "{out:?}");
}

pub(super) fn end_turn(repo: &Repo) {
    let out = claude(repo, "stop", "Stop", object! {"stop_hook_active" => false});
    assert!(out.stdout.is_empty(), "{out:?}");
}

#[test]
fn an_idle_waiter_wakes_once_after_an_orderly_restart() {
    let mut idle = Idle::new(LONG);
    let before = pong(&idle.repo).incarnation;
    stop(&idle.repo, &[]);
    start(&idle.repo);
    assert_ne!(pong(&idle.repo).incarnation, before);
    idle.wakes_once();
}

#[test]
fn an_idle_waiter_wakes_once_after_a_killed_daemon_is_started() {
    let mut idle = Idle::new(LONG);
    kill(&idle.repo);
    start(&idle.repo);
    idle.wakes_once();
}

fn linked(repo: &Repo, name: &str) -> PathBuf {
    let dir = repo.runtime.join(name);
    git(
        repo,
        &["worktree", "add", "--detach", "-q", dir.to_str().unwrap()],
    );
    fs::create_dir_all(dir.join("node_modules")).unwrap();
    dir
}

fn attended(
    repo: &Repo,
    dir: &Path,
    session: &str,
    command: &str,
    event: &str,
    ms: &str,
) -> Waiter {
    let mut child = repo
        .cli()
        .current_dir(dir)
        .env("CLAUDE_CODE_SESSION_ATTENDED", "1")
        .env("SQUEAL_WAITER_TIMEOUT_MS", ms)
        .args(["hook", "claude-code", command])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let payload = claude_payload(
        event,
        object! {"session_id" => session, "stop_hook_active" => false},
    );
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.as_bytes())
        .unwrap();
    Waiter(Some(child))
}

/// A linked worktree in the same clone, with an attended session and waiter.
fn sibling(repo: &Repo) -> (PathBuf, Waiter) {
    let dir = linked(repo, "sibling");
    let hook = |name| attended(repo, &dir, "sibling", name, "SessionStart", LONG);
    let out = hook("session-start").output();
    assert!(text(&out).contains("registered at revision"), "{out:?}");
    let waiter = hook("waiter");
    (dir, waiter)
}

/// The registration serving `root`, `None` when the clone serves it nothing.
fn engine(repo: &Repo, root: &Path) -> Option<String> {
    let layout = Scratch::open_live_in(&repo.root, Some(repo.runtime.clone())).unwrap();
    let stats = super::super::super::call(&layout, &pong(repo), Request::Stats);
    let id = worktree_id_of_real_path(root.to_str().unwrap());
    let rows = stats["roots"].as_array().unwrap();
    rows.iter()
        .find(|r| r["worktree"].as_str() == Some(&id))
        .and_then(|r| r["registration"].as_str().map(str::to_owned))
}

#[test]
fn an_idle_waiter_wakes_once_after_only_its_root_restarts() {
    let mut idle = Idle::new(LONG);
    let (dir, mut other) = sibling(&idle.repo);
    idle.repo.roots.borrow_mut().push(dir.clone());
    let own = idle.repo.root.clone();
    let daemon = pong(&idle.repo).incarnation;
    let (first, peer) = (engine(&idle.repo, &own), engine(&idle.repo, &dir));
    assert!(first.is_some() && peer.is_some());
    let out = idle.repo.cli().arg("stop").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(engine(&idle.repo, &own), None);
    start(&idle.repo);
    let next = engine(&idle.repo, &own);
    assert!(next.is_some() && next != first);
    idle.wakes_once();
    // The sibling kept its daemon, its engine and its own quiet waiter.
    assert_eq!(pong(&idle.repo).incarnation, daemon);
    assert_eq!(engine(&idle.repo, &dir), peer);
    assert!(alive(&mut other));
}

/// The prompt ends the old waiter without news. The new turn's Stop arms its
/// own, even while the old one still holds the lock at the replacement owner.
#[test]
fn a_prompt_during_the_restart_ends_the_old_waiter_and_the_next_stop_wakes() {
    for killed in [false, true] {
        for overlap in [false, true] {
            let mut idle = Idle::new(LONG);
            if overlap {
                idle.waiter.pause(&idle.repo);
            }
            if killed {
                kill(&idle.repo);
            } else {
                stop(&idle.repo, &[]);
            }
            let before = turn(&idle.repo, &idle.key).0;
            start(&idle.repo);
            prompt(&idle.repo);
            // One step for the prompt and, once the hook has answered it, one
            // for the end of the idle turn. A refused prompt has only the first.
            assert!(turn(&idle.repo, &idle.key).0.turn > before.turn);
            idle.rerun();
            if !overlap {
                quiet(finish(&mut idle.waiter));
            }
            end_turn(&idle.repo);
            let next = Waiter::parked_for(&idle.repo, "Stop", LONG);
            if overlap {
                idle.waiter.signal("-CONT");
                quiet(finish(&mut idle.waiter));
            }
            idle.waiter = next;
            idle.gate = None;
            woke(finish(&mut idle.waiter));
            idle.told_no_more();
        }
    }
}

/// The same turn's other Stop entries reach the new owner beside the waiter:
/// the slow Stop and a losing second waiter while it starts, the fast Stop,
/// whose write refuses a concurrent Poll, once the file is keyed again.
#[test]
fn hooks_of_the_same_turn_beside_the_restart_do_not_end_the_waiter() {
    let mut idle = Idle::new(LONG);
    let before = turn(&idle.repo, &idle.key).0;
    stop(&idle.repo, &[]);
    let repo: &Repo = &idle.repo;
    thread::scope(|scope| {
        scope.spawn(|| (0..3).for_each(|_| quiet(Waiter::start(repo, "Stop", LONG).output())));
        scope.spawn(|| {
            for _ in 0..3 {
                claude(
                    repo,
                    "stop-slow",
                    "Stop",
                    object! {"stop_hook_active" => false},
                );
            }
        });
        start(repo);
    });
    idle.rerun();
    let repo: &Repo = &idle.repo;
    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| (0..8).for_each(|_| end_turn(repo)));
        }
    });
    assert!(turn(&idle.repo, &idle.key).0 == before);
    assert!(alive(&mut idle.waiter));
    idle.gate = None;
    woke(finish(&mut idle.waiter));
    idle.told_no_more();
}

#[test]
fn a_replaced_consumer_ends_the_waiter_without_its_news() {
    let mut idle = Idle::new(LONG);
    idle.waiter.pause(&idle.repo);
    let before = turn(&idle.repo, &idle.key).0;
    stop(&idle.repo, &[]);
    start(&idle.repo);
    claude(&idle.repo, "session-end", "SessionEnd", object! {});
    register(&idle.repo);
    assert!(turn(&idle.repo, &idle.key).0.generation != before.generation);
    idle.rerun();
    idle.gate = None;
    until("the failure", &idle.repo, || {
        results(&idle.repo, "x.test.mjs")
            .iter()
            .any(|r| r.2 == "fail")
    });
    idle.waiter.signal("-CONT");
    quiet(finish(&mut idle.waiter));
}

/// No start: silent, no process of its own, and gone at its own deadline.
/// The debt stays for the next turn's hooks.
#[test]
fn a_waiter_without_a_restart_stays_quiet_until_its_deadline() {
    thread::scope(|scope| {
        for args in [&[][..], &["--until-start"]] {
            scope.spawn(move || {
                let armed = Instant::now();
                let mut idle = Idle::new("15000");
                stop(&idle.repo, args);
                let stopped = Instant::now();
                while alive(&mut idle.waiter) {
                    assert!(!serving(&idle.repo), "the waiter started a daemon");
                    assert!(armed.elapsed() < Duration::from_secs(60));
                    thread::sleep(Duration::from_millis(100));
                }
                assert!(stopped.elapsed() > Duration::from_secs(10));
                quiet(finish(&mut idle.waiter));
                assert_eq!(idle.lock(), State::Free);
                assert!(turn(&idle.repo, &idle.key).1.idle.is_some());
            });
        }
    });
}

/// The host closed stderr: exit 2, a refused vote, no second try. The news
/// is still owed to an explicit later waiter.
#[test]
fn a_broken_output_after_the_restart_is_not_an_accepted_wake() {
    let mut idle = Idle::new(LONG);
    drop(idle.waiter.0.as_mut().unwrap().stderr.take());
    stop(&idle.repo, &[]);
    start(&idle.repo);
    idle.rerun();
    let before = turn(&idle.repo, &idle.key);
    idle.gate = None;
    assert_eq!(finish(&mut idle.waiter).status.code(), Some(2));
    assert!(turn(&idle.repo, &idle.key) == before);
    woke(Waiter::start(&idle.repo, "Stop", "5000").output());
    idle.told_no_more();
}
