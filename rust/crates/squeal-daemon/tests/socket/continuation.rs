use super::*;
use squeal_daemon::{
    receipts::{Authority, Pin, Route, WaitKind},
    writer::Writers,
};
use squeal_hooks::{
    Action, Answer, Event, Generation, Harness, Hook, PiRegistration, Prepare, Reply as HookReply,
};
use std::sync::{
    OnceLock,
    atomic::{AtomicUsize, Ordering::SeqCst},
};

fn consumer<A>(action: A) -> Hook<A> {
    Hook {
        harness: Harness::Pi,
        session: "s".into(),
        agent: "main".into(),
        action,
    }
}

fn generation() -> Generation {
    Generation(format!("g{}", "1".repeat(32)))
}

struct Conversation {
    route: Route,
    book: Authority<(), (Instant, u8)>,
    pin: Pin,
    cancelled: AtomicUsize,
    renewed: OnceLock<Pin>,
}

// The server incarnation is only known after bind. Enroll once before Ready.
#[derive(Default)]
struct Desk(OnceLock<Conversation>);

impl Handler for Desk {
    fn handle(&self, request: Request, by: Instant) -> Reply {
        let c = self.0.get().unwrap();
        let Request::Hook {
            root,
            registration,
            hook,
        } = request
        else {
            return Err(Refusal::Invalid);
        };
        assert_eq!(root.to_str(), Some(c.route.root.as_str()));
        assert!(registration == c.route.registration && hook == consumer(hook.action.clone()));
        let stale = |_| Refusal::Conflict;
        let reply = match hook.action {
            Action::Prepare(p) if p.event == Event::Run => {
                assert!(p.generation == Some(generation()));
                let held = c.book.reserve(&c.pin, by).unwrap();
                HookReply::PiAnswer {
                    generation: generation(),
                    report: Some(c.book.prepare(held, ()).unwrap()),
                    answer: Answer::Run {
                        primer: None,
                        news: Some("header and news".into()),
                    },
                    registration: PiRegistration::Included,
                }
            }
            Action::Verdict { report, accepted } => {
                let pin = c.renewed.get().unwrap_or(&c.pin);
                let (lease, ()) = c.book.vote(pin, &report, accepted).unwrap().unwrap();
                c.book.release(lease).unwrap();
                HookReply::Verdict { report, accepted }
            }
            Action::PrepareKept(p) => {
                assert!(matches!(p.event, Event::Start { source: Some(s) } if s == "reload"));
                assert!(p.generation == Some(generation()));
                HookReply::Answer {
                    generation: Some(generation()),
                    report: None,
                    answer: Answer::Text(None),
                }
            }
            Action::PrepareHanded(p) => {
                assert!(
                    p.generation == Some(generation()) && matches!(p.event, Event::Boundary { .. })
                );
                HookReply::PiAnswer {
                    generation: generation(),
                    report: None,
                    answer: Answer::Text(Some("more news".into())),
                    registration: PiRegistration::Cleared,
                }
            }
            Action::Prepare(p) if matches!(p.event, Event::Boundary { .. }) => {
                // Simulate the durable CAS. The new reservation and vote use real authority.
                assert!(p.generation == Some(generation()));
                c.book.revoke(&c.pin).map_err(stale)?;
                c.book.drain().unwrap();
                let next = Generation(format!("g{}", "2".repeat(32)));
                let pin = c.book.enroll(consumer(next.clone())).unwrap();
                let held = c.book.reserve(&pin, by).unwrap();
                let report = c.book.prepare(held, ()).unwrap();
                let other = c
                    .book
                    .enroll(Hook {
                        session: "other".into(),
                        ..consumer(next.clone())
                    })
                    .unwrap();
                assert!(c.book.vote(&other, &report, true).is_err());
                assert!(c.book.vote(&c.pin, &report, true).is_err());
                assert!(c.renewed.set(pin).is_ok());
                HookReply::Renewed {
                    prior: generation(),
                    generation: next,
                    report,
                    answer: Answer::Text(Some("repeated header".into())),
                }
            }
            Action::Prepare(p) => {
                assert!(
                    p.generation == Some(generation()) && matches!(p.event, Event::Wait { .. })
                );
                let wait = c
                    .book
                    .wait(&c.pin, WaitKind::Idle, by, (by, 0))
                    .map_err(stale)?;
                HookReply::Pending { wait, retry_ms: 1 }
            }
            Action::Poll(id) => {
                let mut poll = c.book.poll(&c.pin, &id).map_err(stale)?;
                assert_eq!(poll.deadline(), poll.state.0);
                poll.state.1 += 1;
                let retry_ms = if poll.state.1 == 2 { 1000 } else { 1 };
                let wait = c.book.defer(poll).map_err(stale)?;
                assert!(c.book.cancel(&c.pin, &id).is_err());
                HookReply::Pending { wait, retry_ms }
            }
            Action::Cancel(id) => {
                let poll = c.book.poll(&c.pin, &id).map_err(stale)?;
                assert_eq!(poll.state, (poll.deadline(), 2));
                c.book.cancel(&c.pin, &id).map_err(stale)?;
                assert!(c.book.defer(poll).is_err());
                c.cancelled.fetch_add(1, SeqCst);
                HookReply::Cancelled(id)
            }
        };
        Ok(reply.encode()?)
    }
}

fn conversation(run: impl FnOnce(&Scratch, &Route)) {
    let (tmp, scratch, lock) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    let desk = Arc::new(Desk::default());
    let server = Server::bind(&scratch, &lock, desk.clone()).unwrap();
    let route = Route {
        root: tmp.path().canonicalize().unwrap().to_str().unwrap().into(),
        registration: "ef".repeat(16),
        server: server.incarnation().into(),
    };
    let book = Authority::new(route.clone(), &writers);
    let pin = book.enroll(consumer(generation())).unwrap();
    let c = desk.0.get_or_init(|| Conversation {
        route,
        book,
        pin,
        cancelled: AtomicUsize::new(0),
        renewed: OnceLock::new(),
    });
    server.ready();
    run(&scratch, &c.route);
    server.close().unwrap();
    assert_eq!(c.cancelled.load(SeqCst), 1);
    c.book.retire();
    c.book.fence().unwrap();
    writers.close().unwrap();
}

#[test]
fn each_defer_replaces_the_token_not_the_deadline() {
    conversation(|scratch, route| {
        let end = Instant::now() + Duration::from_secs(5);
        let owner = ping(scratch, end).unwrap();
        let ask = |action| {
            call(
                scratch,
                &owner,
                &Request::Hook {
                    root: route.root.clone().into(),
                    registration: route.registration.clone(),
                    hook: consumer(action),
                },
                end,
            )
            .unwrap()
            .map(|value| HookReply::decode(&value).unwrap())
        };
        let pending = |action| {
            let HookReply::Pending { wait, .. } = ask(action).unwrap() else {
                panic!("expected pending")
            };
            wait
        };
        let mut id = pending(Action::Prepare(Box::new(Prepare {
            generation: Some(generation()),
            started_ms: 100,
            process: None,
            command: "squeal".into(),
            skill: None,
            event: Event::Wait { timeout_ms: 5000 },
        })));
        for _ in 0..2 {
            let next = pending(Action::Poll(id.clone()));
            assert!(next != id);
            assert!(matches!(ask(Action::Poll(id)), Err(Refusal::Conflict)));
            id = next;
        }
        assert!(ask(Action::Cancel(id.clone())).unwrap() == HookReply::Cancelled(id));
    });
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn js_follows_two_rotations_and_cancels_the_latest() {
    conversation(|scratch, route| {
        let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
        assert!(node.is_absolute());
        let script =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/socket/continuation.mjs");
        let mut child = Command::new(node)
            .env_clear()
            .current_dir(&route.root)
            .arg(script)
            .env("ENDPOINT", scratch.socket().unwrap())
            .env("CLONE", scratch.clone_id())
            .env("VERSION", VERSION)
            .env("SERVER", &route.server)
            .env("REGISTRATION", &route.registration)
            .env("ROOT", &route.root)
            .env("GENERATION", generation().0)
            .spawn()
            .unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            if Instant::now() >= end {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("client timed out");
            }
            thread::sleep(Duration::from_millis(10));
        }
    });
}
