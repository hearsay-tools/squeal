//! 032-161: first native answer and one-shot controls over scratch only.
use squeal_daemon::{
    invocation::native::{Client, Target},
    launch::ServerGuard,
    scratch::Scratch,
    socket::{
        self, Handler, Pong, Request, Server, Settings,
        native::{Operation, Prior, Reply, Route, Stamp},
    },
};
use squeal_hooks::{
    Action, Answer, Event, Generation, Harness, Hook, Prepare, Reply as H, ReportId, WaitId,
};
use std::{
    collections::VecDeque,
    fs,
    os::unix::fs::PermissionsExt,
    process::Command,
    sync::{Arc, Mutex, OnceLock, atomic::AtomicBool},
    time::{Duration, Instant},
};

struct Fixture {
    _dir: tempfile::TempDir,
    scratch: Scratch,
    settings: Settings,
    cancelled: AtomicBool,
    guard: OnceLock<ServerGuard>,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            Command::new("sh")
                .args(["-c", "umask 077; exec git init -q"])
                .env_clear()
                .env("PATH", std::env::var_os("PATH").unwrap())
                .current_dir(&root)
                .status()
                .unwrap()
                .success()
        );
        let scratch = Scratch::initialize(&root).unwrap();
        let settings = Settings {
            home: root.join("home"),
            git: root.join("git"),
            node: root.join("node"),
            bundle: root.join("bundle"),
            env: [("FIXTURE".into(), "test".into())].into(),
            root,
        };
        Self {
            _dir: dir,
            scratch,
            settings,
            cancelled: AtomicBool::new(false),
            guard: OnceLock::new(),
        }
    }

    fn client(&self, target: Target) -> Client {
        Client {
            scratch: self.scratch.clone(),
            settings: self.settings.clone(),
            anchor: self.settings.root.clone(),
            dev: std::env::current_exe().unwrap(),
            target,
            deadline: by(),
        }
    }

    fn serve<T>(&self, steps: Vec<(Request, H)>, run: impl FnOnce(Pong) -> T) -> T {
        let steps = steps
            .into_iter()
            .map(|(req, reply)| {
                let route = match &req {
                    Request::Native {
                        op:
                            Operation::Admit {
                                engine: Some(id), ..
                            },
                        ..
                    } => Route::Engine(id.clone()),
                    Request::Hook { registration, .. } => Route::Engine(registration.clone()),
                    _ => Route::History(epoch()),
                };
                (req, route, reply)
            })
            .collect();
        self.serve_routes(steps, run)
    }

    fn serve_routes<T>(&self, steps: Vec<(Request, Route, H)>, run: impl FnOnce(Pong) -> T) -> T {
        let guard = self
            .guard
            .get_or_init(|| ServerGuard::acquire(&self.scratch).unwrap());
        let script = Arc::new(Script(Mutex::new(steps.into())));
        let server = Server::bind(&self.scratch, guard.lifetime_file(), script.clone()).unwrap();
        server.ready();
        let result = run(socket::ping(&self.scratch, by()).unwrap());
        server.close().unwrap();
        assert!(script.0.lock().unwrap().is_empty());
        result
    }

    fn native(&self, op: Operation, hook: Hook) -> Request {
        Request::Native {
            settings: self.settings.clone(),
            op,
            hook,
        }
    }

    fn admit(&self, engine: Option<String>) -> Request {
        self.native(
            Operation::Admit {
                engine,
                prior: expected(),
            },
            wait(),
        )
    }

    fn history(&self, action: Action) -> Request {
        self.native(
            Operation::Control { epoch: epoch() },
            Hook { action, ..wait() },
        )
    }
}

struct Script(Mutex<VecDeque<(Request, Route, H)>>);
impl Handler for Script {
    fn handle(&self, req: Request, _: Instant) -> socket::Reply {
        let mut steps = self.0.lock().unwrap();
        let (expected, route, reply) = steps.pop_front().unwrap();
        match (expected, req) {
            (
                Request::Native { settings, op, hook },
                Request::Native {
                    settings: s,
                    op: o,
                    hook: h,
                },
            ) => {
                assert!(settings == s && op == o && hook == h);
                Reply::Hook { route, reply }.encode(&op, &hook)
            }
            (
                Request::Hook {
                    root,
                    registration,
                    hook,
                },
                Request::Hook {
                    root: r,
                    registration: id,
                    hook: h,
                },
            ) => {
                assert!(root == r && registration == id && hook == h);
                assert!(route == Route::Engine(id));
                Ok(reply.encode()?)
            }
            _ => panic!("wrong route"),
        }
    }
}

fn by() -> Instant {
    Instant::now() + Duration::from_secs(3)
}
fn epoch() -> String {
    format!("h{}", "ab".repeat(16))
}
fn generation(id: u8) -> Generation {
    Generation(format!("g{id:032x}"))
}
fn expected() -> Prior {
    Prior::Expected(Stamp {
        generation: generation(1),
        turn: u64::MAX,
        leave: None,
    })
}
fn prepare(event: Event) -> Hook {
    Hook {
        harness: Harness::ClaudeCode,
        session: "session".into(),
        agent: "main".into(),
        action: Action::Prepare(Box::new(Prepare {
            generation: None,
            started_ms: 123,
            process: None,
            command: "squeal".into(),
            skill: None,
            event,
        })),
    }
}
fn wait() -> Hook {
    prepare(Event::Wait { timeout_ms: 5000 })
}
fn token(id: u8) -> WaitId {
    WaitId(format!("w{id:032x}"))
}
fn pending(id: u8) -> H {
    H::Pending {
        wait: token(id),
        retry_ms: 5,
    }
}

#[test]
fn history_polls_on_the_first_epoch_and_cancels_the_rotated_wait() {
    let f = Fixture::new();
    let script = vec![
        (f.admit(None), pending(1)),
        (f.history(Action::Poll(token(1))), pending(2)),
        (f.history(Action::Cancel(token(2))), H::Cancelled(token(2))),
    ];
    f.serve(script, |owner| {
        let first = f
            .client(Target::Ready(owner))
            .admit(None, expected(), wait(), &f.cancelled)
            .unwrap();
        assert!(first.reply() == &pending(1));
        let second = first.poll(&f.cancelled).unwrap();
        assert!(second.reply() == &pending(2));
        second.cancel().unwrap();
    });
}

fn report() -> ReportId {
    ReportId(format!("r{}", "cc".repeat(16)))
}
fn held(id: u8, answer: Answer) -> H {
    H::Answer {
        generation: Some(generation(id)),
        report: Some(report()),
        answer,
    }
}
fn vote(accepted: bool) -> (Action, H) {
    (
        Action::Verdict {
            report: report(),
            accepted,
        },
        H::Verdict {
            report: report(),
            accepted,
        },
    )
}

#[path = "native_caller/live.rs"]
mod live;

#[path = "native_caller/private.rs"]
mod private;

#[path = "native_caller/observe.rs"]
mod observe;
