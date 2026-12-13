//! Real socket framing and subprocess stdio. The desk scripts the decision,
//! not the CLI or the offline lifecycle writer.
#[path = "desk/before.rs"]
mod before;
#[path = "desk/routes.rs"]
mod routes;

use super::*;
use squeal_daemon::{
    socket::{
        Handler, Reply, Request, Server,
        native::{Operation, Prior},
    },
    waiter_lock,
};
use squeal_hooks::{
    Action, Answer, Event, Generation, Lifecycle, LifecycleReply, Origin, Reply as Response,
    ReportId,
};
use std::{
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

const REG: &str = "0123456789abcdef0123456789abcdef";
fn generation() -> Generation {
    Generation(format!("g{REG}"))
}
fn report() -> ReportId {
    ReportId(format!("r{REG}"))
}
struct Desk<F> {
    server: OnceLock<String>,
    steps: Mutex<usize>,
    reply: F,
}
impl<F> Handler for Desk<F>
where
    F: Fn(usize, Request, &str) -> Value + Sync + Send + 'static,
{
    fn handle(&self, request: Request, _: Instant) -> Reply {
        let n = {
            let mut n = self.steps.lock().unwrap();
            *n += 1;
            *n
        };
        Ok((self.reply)(n, request, self.server.get().unwrap()))
    }
}
fn serve(
    f: &Fixture,
    count: usize,
    reply: impl Fn(usize, Request, &str) -> Value + Sync + Send + 'static,
    run: impl FnOnce(),
) {
    let desk = Arc::new(Desk {
        server: OnceLock::new(),
        steps: Mutex::new(0),
        reply,
    });
    let guard = ServerGuard::acquire(&f.scratch).unwrap();
    let server = Server::bind(&f.scratch, guard.lifetime_file(), desk.clone()).unwrap();
    desk.server.set(server.incarnation().into()).unwrap();
    server.ready();
    run();
    server.close().unwrap();
    assert_eq!(*desk.steps.lock().unwrap(), count);
    assert!(!f.marker("launched") && !f.marker("probed"));
}
fn held(g: Generation, answer: Answer) -> Value {
    Response::Answer {
        generation: Some(g),
        report: Some(report()),
        answer,
    }
    .encode()
    .unwrap()
}
fn vote(action: Action) -> Value {
    assert!(
        action
            == Action::Verdict {
                report: report(),
                accepted: true
            }
    );
    Response::Verdict {
        report: report(),
        accepted: true,
    }
    .encode()
    .unwrap()
}
fn stats(server: &str, root: &Path) -> Value {
    object! {"server"=>server,"roots"=>array![object!{"worktree"=>worktree_id_of_real_path(root.to_str().unwrap()),"phase"=>"active","registration"=>REG}]}
}

fn peer(server: &str) -> Value {
    object! {"server"=>server, "roots"=>array![]}
}
fn preflight(eligible: bool) -> Value {
    object! {"native"=>array!["preflight", eligible, Value::Null]}
}
fn admitted(reply: Value) -> Value {
    object! {"native"=>array!["admit", REG, reply]}
}

#[path = "desk/session.rs"]
mod session;

#[test]
fn antigravity_timeout_drops_a_late_denial_without_a_vote() {
    let f = Fixture::new();
    f.schema();
    let root = f.root.clone();
    let (release, gate) = std::sync::mpsc::channel();
    let gate = Mutex::new(gate);
    serve(
        &f,
        2,
        move |n, r, server| match (n, r) {
            (1, Request::Stats) => stats(server, &root),
            (
                2,
                Request::Native {
                    op:
                        Operation::Admit {
                            engine: Some(registration),
                            prior: Prior::Missing,
                        },
                    hook,
                    ..
                },
            ) => {
                assert_eq!(registration, REG);
                assert!(
                    matches!(hook.action,Action::Prepare(p) if matches!(p.event,Event::Before{..}))
                );
                gate.lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(4))
                    .unwrap();
                admitted(held(generation(), Answer::Deny("too late".into())))
            }
            _ => panic!("unexpected call {n}"),
        },
        || {
            let started = Instant::now();
            let payload = object! {
                "cwd" => f.root.to_str().unwrap(), "hookEventName" => "PreToolUse",
                "conversationId" => "s", "toolCall" => object!{"name" => "edit_file"}
            };
            silent(f.run("antigravity", "pre-tool-use", payload));
            assert!(
                (Duration::from_millis(1400)..Duration::from_secs(4)).contains(&started.elapsed())
            );
            release.send(()).unwrap();
        },
    );
}

#[test]
fn waiter_excludes_a_competitor_through_grace_and_pins_the_real_open_through_vote() {
    let f = Fixture::new();
    f.schema();
    let key = f.key("main");
    let first = f.spawn("claude-code", "waiter", event(&f.root, ""));
    let end = Instant::now() + Duration::from_secs(3);
    loop {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(50));
        if waiter_lock::state(&f.scratch, &key).unwrap() == waiter_lock::State::Held {
            break;
        }
    }
    silent(f.run("claude-code", "waiter", event(&f.root, "")));
    // Real offline lifecycle. The companion waiter must neither start a daemon
    // nor synthesize a consumer of its own.
    assert!(!f.marker("launched") && f.debt("main").is_none());
    silent(f.run("claude-code", "session-start", event(&f.root, "startup")));
    let g = Generation(f.debt("main").unwrap().0);
    fs::remove_file(f.file.with_file_name("launched")).unwrap();
    let root = f.root.clone();
    let scratch = f.scratch.clone();
    serve(
        &f,
        3,
        move |n, request, server| {
            assert_eq!(
                waiter_lock::state(&scratch, &key).unwrap(),
                waiter_lock::State::Held
            );
            match (n, request) {
                (1, Request::Stats) => stats(server, &root),
                (
                    2,
                    Request::Native {
                        op:
                            Operation::Admit {
                                engine: Some(registration),
                                prior: Prior::Expected(stamp),
                            },
                        hook,
                        ..
                    },
                ) => {
                    assert_eq!(registration, REG);
                    assert!(stamp.generation == g && stamp.turn == 0 && stamp.leave.is_none());
                    let Action::Prepare(p) = hook.action else {
                        panic!()
                    };
                    assert!(
                        p.generation.as_ref() == Some(&g) && matches!(p.event, Event::Wait { .. })
                    );
                    admitted(held(g.clone(), Answer::Wake("wake!".into())))
                }
                (
                    3,
                    Request::Hook {
                        registration, hook, ..
                    },
                ) => {
                    assert_eq!(registration, REG);
                    vote(hook.action)
                }
                _ => panic!("unexpected call {n}"),
            }
        },
        || {
            let output = first.wait_with_output().unwrap();
            assert_eq!(output.status.code(), Some(2));
            assert_eq!(output.stderr, b"wake!");
            assert!(output.stdout.is_empty());
        },
    );
    assert_eq!(
        waiter_lock::state(&f.scratch, &f.key("main")).unwrap(),
        waiter_lock::State::Free
    );
    silent(f.run("claude-code", "session-end", event(&f.root, "")));
    assert_eq!(
        waiter_lock::state(&f.scratch, &f.key("main")).unwrap(),
        waiter_lock::State::Absent
    );
}

#[path = "desk/endings.rs"]
mod endings;

#[test]
fn cancelling_a_quiet_registered_waiter_releases_exclusion_without_private_admission() {
    let f = Fixture::new();
    f.schema();
    silent(f.run("claude-code", "session-start", event(&f.root, "startup")));
    let before = f.debt("main").unwrap();
    fs::remove_file(f.file.with_file_name("launched")).unwrap();
    let mut child = f.spawn("claude-code", "waiter", event(&f.root, ""));
    let key = f.key("main");
    let state = || waiter_lock::state(&f.scratch, &key).unwrap();
    let end = Instant::now() + Duration::from_secs(3);
    while state() != waiter_lock::State::Held {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(10));
    }
    // Stay absent for more than one poll. A private entry would leave a
    // marker in pair::respond, and a Miss would end the invocation.
    std::thread::sleep(Duration::from_millis(350));
    assert!(child.try_wait().unwrap().is_none());
    child.kill().unwrap();
    assert!(!child.wait().unwrap().success());
    assert_eq!(state(), waiter_lock::State::Free);
    assert_eq!(f.debt("main").unwrap(), before);
    assert!(!f.marker("admitted") && !f.marker("launched") && !f.marker("probed"));
}

#[test]
fn waiter_rejects_policy_drift_during_owner_selection() {
    let f = Fixture::new();
    f.schema();
    silent(f.run("claude-code", "session-start", event(&f.root, "startup")));
    fs::remove_file(f.file.with_file_name("launched")).unwrap();
    let root = f.root.clone();
    serve(
        &f,
        1,
        move |n, request, server| match (n, request) {
            (1, Request::Stats) => {
                fs::write(
                    root.join("squeal.config.json"),
                    r#"{"stop":{"waitMs":123}}"#,
                )
                .unwrap();
                peer(server)
            }
            _ => panic!("unexpected call {n}"),
        },
        || silent(f.run("claude-code", "waiter", event(&f.root, ""))),
    );
    assert!(!f.marker("admitted"));
}
