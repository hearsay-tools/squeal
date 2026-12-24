//! Drive the real provider against a synthetic Ready inventory on a disposable clone.
use crate::hook::{
    Routes,
    fixture::{Fixture, Root},
    provider::Client,
};
use squeal_daemon::{
    consumers::{self, Facts, Key},
    invocation::{self, Decision, Entry, Streams},
    launch::ServerGuard,
    scratch::Scratch,
    session_roots::SessionRoots,
    socket::{
        self, Handler, Refusal, Request, Server, Settings,
        native::{Operation, Prior, Reply, Route},
    },
    writer::{Completion, Job, Priority, Writer, Writers},
};
use squeal_hooks::{Action, Answer, Event, Generation, Harness, Origin, shell::Options};
use squeal_json::{array, object};
use squeal_store::{StoreKind, layout::worktree_id_of_real_path};
use std::{
    cell::RefCell,
    fs,
    io::{Read, Write, pipe},
    os::unix::fs::PermissionsExt,
    process::Command,
    sync::{Arc, Mutex, OnceLock, atomic::AtomicBool},
    time::{Duration, Instant},
};

const ENGINE: &str = "abcdabcdabcdabcdabcdabcdabcdabcd";
const MAIN: &str = concat!(
    r#"{"session_id":"s","#,
    r#""cwd":".","#,
    r#""hook_event_name":"Stop"}"#,
);

fn fixture() -> (tempfile::TempDir, Fixture) {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&cwd, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("/bin/sh")
            .env_clear()
            .current_dir(&cwd)
            .args(["-c", "umask 077; exec /usr/bin/git init -q"])
            .status()
            .unwrap()
            .success()
    );
    let sessions = cwd.join("sessions");
    fs::create_dir(&sessions).unwrap();
    fs::set_permissions(&sessions, fs::Permissions::from_mode(0o700)).unwrap();
    let root = Root {
        anchor: cwd.clone(),
        scratch: Scratch::initialize(&cwd).unwrap(),
        settings: Settings {
            root: cwd.clone(),
            home: cwd.clone(),
            git: "/usr/bin/git".into(),
            node: "/bin/false".into(),
            bundle: "/no/bundle".into(),
            env: Default::default(),
        },
    };
    (
        tmp,
        Fixture {
            cwd,
            sessions,
            dev: "/bin/false".into(),
            options: Options::new(Harness::Codex, "squeal".into(), |_| None),
            process: None,
            roots: vec![root],
        },
    )
}

fn invoke(f: &Fixture, body: &str) -> Decision {
    let roots = RefCell::new(
        SessionRoots::new(
            &f.sessions,
            &f.cwd,
            f.options.harness,
            &[(&f.cwd, &f.roots[0].scratch)],
        )
        .unwrap(),
    );
    let origin = Instant::now();
    let entry = Entry {
        name: "stop-slow",
        options: &f.options,
        process: None,
        started_ms: 12345,
        deadline: origin + Duration::from_secs(3),
        cancelled: &AtomicBool::new(false),
    };
    let mut client = Client {
        fixture: f,
        roots: &roots,
        origin,
        waiter: None,
        probe: None,
    };
    let (input, mut w) = pipe().unwrap();
    w.write_all(body.as_bytes()).unwrap();
    drop(w);
    let (mut output, writer) = pipe().unwrap();
    let out = invocation::run(
        &entry,
        Streams::new(&input, &writer, &writer),
        &mut Routes(&roots),
        &mut client,
        |_| true,
    );
    drop(writer);
    assert_eq!(output.read(&mut [0]).unwrap(), 0);
    assert_eq!(out.exit, 0);
    out.decision
}

fn register(writer: &Writer, id: &str) -> Generation {
    let key = Key::new(id, "s", "main").unwrap();
    let mut ticket = writer
        .submit(Job::new(id, Priority::Edit, move |tx| {
            let origin = Origin::Start {
                source: Some("resume".into()),
            };
            let pin =
                consumers::open(tx, &key, &origin, &Facts::new(100, Harness::Codex))?.consumer;
            Ok(pin.generation().clone())
        }))
        .unwrap();
    let by = Instant::now() + Duration::from_secs(2);
    loop {
        match ticket.poll() {
            Some(Completion::Committed(g)) => return g,
            Some(_) => panic!("registration failed"),
            None => {
                assert!(Instant::now() < by);
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

#[derive(Default)]
struct Peer {
    server: OnceLock<String>,
    id: String,
    engine: bool,
    replace: Option<Writer>,
    seen: Mutex<Vec<Request>>,
}

impl Handler for Peer {
    fn handle(&self, req: Request, _: Instant) -> socket::Reply {
        let result = match &req {
            Request::Stats => {
                if let Some(writer) = &self.replace {
                    register(writer, &self.id);
                }
                let roots = if self.engine {
                    array![
                        object! {"worktree"=>self.id.as_str(), "phase"=>"active", "registration"=>ENGINE}
                    ]
                } else {
                    array![]
                };
                Ok(object! {"server"=>self.server.get().unwrap(), "roots"=>roots})
            }
            Request::Native {
                op:
                    op @ Operation::Admit {
                        prior: Prior::Expected(stamp),
                        ..
                    },
                hook,
                ..
            } if self.replace.is_none() => {
                let route = if self.engine {
                    Route::Engine(ENGINE.into())
                } else {
                    Route::History(format!("h{ENGINE}"))
                };
                Reply::Hook {
                    route,
                    reply: squeal_hooks::Reply::Answer {
                        generation: Some(stamp.generation.clone()),
                        report: None,
                        answer: Answer::Silent,
                    },
                }
                .encode(op, hook)
            }
            _ => Err(Refusal::Conflict),
        };
        self.seen.lock().unwrap().push(req);
        result
    }
}

#[test]
fn ready_gets_one_admit_with_original_main_stamp_even_if_selection_races_replacement() {
    for (engine, replace) in [(true, false), (false, false), (true, true)] {
        let (_tmp, f) = fixture();
        let root = &f.roots[0];
        let guard = ServerGuard::acquire(&root.scratch).unwrap();
        let writers = Writers::open(&root.scratch).unwrap();
        let writer = writers.writer(StoreKind::Main);
        let id = worktree_id_of_real_path(f.cwd.to_str().unwrap());
        let original = register(&writer, &id);
        let peer = Arc::new(Peer {
            id,
            engine,
            replace: replace.then_some(writer),
            ..Peer::default()
        });
        let server = Server::bind(&root.scratch, guard.lifetime_file(), peer.clone()).unwrap();
        peer.server.set(server.incarnation().into()).unwrap();
        server.ready();
        let decision = invoke(&f, MAIN);
        server.close().unwrap();
        writers.close().unwrap();
        let seen = peer.seen.lock().unwrap();
        let [
            Request::Stats,
            Request::Native {
                settings,
                op:
                    Operation::Admit {
                        engine: selected,
                        prior: Prior::Expected(stamp),
                    },
                hook,
            },
        ] = seen.as_slice()
        else {
            panic!("expected Stats and a single native Admit")
        };
        assert!(*settings == root.settings && selected.as_deref() == engine.then_some(ENGINE));
        assert!(stamp.generation == original && stamp.turn == 0 && stamp.leave.is_none());
        assert!(
            matches!(&hook.action, Action::Prepare(p) if p.generation.is_none() && p.started_ms == 12345 && matches!(p.event, Event::StopSlow { guarded: false }))
        );
        let expected = if replace {
            Decision::Miss
        } else {
            Decision::Silent
        };
        assert_eq!(decision, expected);
    }
}

#[test]
fn unregistered_guarded_and_child_stop_do_not_select_or_launch() {
    let (_tmp, mut f) = fixture();
    let root = &f.roots[0];
    let guard = ServerGuard::acquire(&root.scratch).unwrap();
    Writers::open(&root.scratch).unwrap().close().unwrap();
    let peer = Arc::new(Peer::default());
    let server = Server::bind(&root.scratch, guard.lifetime_file(), peer.clone()).unwrap();
    peer.server.set(server.incarnation().into()).unwrap();
    server.ready();
    assert_eq!(invoke(&f, MAIN), Decision::Silent);
    assert_eq!(
        invoke(
            &f,
            concat!(
                r#"{"session_id":"s","#,
                r#""cwd":".","#,
                r#""hook_event_name":"Stop","#,
                r#""agent_id":"child"}"#,
            )
        ),
        Decision::Skipped
    );
    f.options.harness = Harness::Antigravity;
    assert_eq!(
        invoke(
            &f,
            concat!(
                r#"{"conversationId":"s","#,
                r#""cwd":".","#,
                r#""hookEventName":"Stop","#,
                r#""fullyIdle":false}"#,
            )
        ),
        Decision::Skipped
    );
    server.close().unwrap();
    assert!(peer.seen.lock().unwrap().is_empty());
}

#[test]
fn confirmed_absence_calls_only_the_ordinary_pair_even_on_loss() {
    // It lets the lifetime lock go, and the hook takes it next.
    if crate::hook::isolation::run_exact(Duration::from_secs(30), |_| {}) {
        return;
    }
    let (_tmp, mut f) = fixture();
    let scratch = &f.roots[0].scratch;
    let guard = ServerGuard::acquire(scratch).unwrap();
    let writers = Writers::open(scratch).unwrap();
    let id = worktree_id_of_real_path(f.cwd.to_str().unwrap());
    register(&writers.writer(StoreKind::Main), &id);
    writers.close().unwrap();
    drop(guard);
    f.dev = f.cwd.join("dev");
    fs::write(&f.dev, "#!/bin/sh\necho \"$1\" >> \"$2/entries\"\nexit 1\n").unwrap();
    fs::set_permissions(&f.dev, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(invoke(&f, MAIN), Decision::Miss);
    assert_eq!(
        fs::read_to_string(f.cwd.join("entries")).unwrap(),
        "private-pair\n"
    );
}
