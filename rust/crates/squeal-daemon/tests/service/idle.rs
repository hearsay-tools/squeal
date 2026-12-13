//! Live idle driver tests.
use super::*;
use crate::{consumers, socket};
use squeal_hooks::{Answer, Reply, WaitId};

struct Session<'a> {
    f: &'a Fixture,
    registration: String,
    who: Hook<Generation>,
}

impl<'a> Session<'a> {
    fn new(f: &'a Fixture, registration: &str, name: &str, harness: Harness) -> Self {
        let hook = Hook {
            session: name.into(),
            agent: "main".into(),
            harness,
            action: Lifecycle::Open {
                origin: Origin::InTurn { primed: false },
                process: None,
            },
        };
        let v = f
            .service
            .dispatch(
                Request::HookLifecycle {
                    root: f.settings.root.clone(),
                    hook: hook.clone(),
                },
                end(),
            )
            .unwrap();
        let LifecycleReply::Opened(g) = LifecycleReply::decode(&v).unwrap() else {
            panic!("open")
        };
        Self {
            f,
            registration: registration.into(),
            who: Hook {
                action: g,
                harness,
                session: hook.session,
                agent: hook.agent,
            },
        }
    }
    fn hook(&self, action: Action) -> Hook {
        Hook {
            session: self.who.session.clone(),
            agent: "main".into(),
            harness: self.who.harness,
            action,
        }
    }
    fn action(&self, event: Event, age: i64) -> Action {
        Action::Prepare(Box::new(Prepare {
            generation: Some(self.who.action.clone()),
            started_ms: hooks::now().unwrap() - age,
            process: None,
            command: "sq".into(),
            skill: None,
            event,
        }))
    }
    fn call(&self, action: Action) -> Result<Reply, Refusal> {
        self.call_by(action, end())
    }
    fn call_by(&self, action: Action, by: Instant) -> Result<Reply, Refusal> {
        let hook = self.hook(action);
        let hook = Hook::decode(&hook.encode().unwrap()).unwrap();
        let v = self.f.service.dispatch(
            Request::Hook {
                registration: self.registration.clone(),
                root: self.f.settings.root.clone(),
                hook,
            },
            by,
        )?;
        Ok(Reply::decode(&v).unwrap())
    }
    fn wait(&self) -> Action {
        self.action(Event::Wait { timeout_ms: 60_000 }, 11_000)
    }
    fn park(&self) -> WaitId {
        pending(self.call(self.wait()).unwrap())
    }
    fn read<T>(
        &self,
        read: impl FnOnce(&rusqlite::Transaction<'_>, &consumers::Pin) -> rusqlite::Result<T>,
    ) -> T {
        let root = self.f.settings.root.to_str().unwrap();
        let key = consumers::Key::new(
            &squeal_store::layout::worktree_id_of_real_path(root),
            self.who.session.as_str().unwrap(),
            "main",
        )
        .unwrap();
        writer::snapshot(&self.f.service.scratch, StoreKind::Main, |tx| {
            let pin = key.resolve(tx)?.unwrap();
            assert!(pin.generation() == &self.who.action);
            read(tx, &pin)
        })
        .unwrap()
    }
    fn contact(&self) -> (i64, Option<i64>) {
        self.read(|tx, pin| {
            tx.query_row(
                "SELECT last_seen_at,last_delivered_at FROM consumers WHERE session_id=?",
                [&pin.key().identity().session_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
    }
}
fn pending(reply: Reply) -> WaitId {
    let Reply::Pending {
        wait,
        retry_ms: 250,
    } = reply
    else {
        panic!("expected wait")
    };
    wait
}

#[test]
fn parked_waiters_do_not_reserve_or_block_foreground() {
    struct Route(Arc<Fixture>);
    impl Handler for Route {
        fn handle(&self, req: Request, by: Instant) -> socket::Reply {
            self.0.service.dispatch(req, by)
        }
    }
    let f = Arc::new(Fixture::new());
    let id = f.register();
    let scratch = &f.service.scratch;
    let server = Server::bind(
        scratch,
        f._guard.lifetime_file(),
        Arc::new(Route(f.clone())),
    )
    .unwrap();
    server.ready();
    let pong = socket::ping(scratch, end()).unwrap();
    let call = |s: &Session<'_>, action| {
        let req = Request::Hook {
            root: f.settings.root.clone(),
            registration: id.clone(),
            hook: s.hook(action),
        };
        socket::call(scratch, &pong, &req, end())
            .unwrap()
            .map(|v| Reply::decode(&v).unwrap())
    };
    let sessions: Vec<_> = (0..8)
        .map(|i| Session::new(&f, &id, &format!("s{i}"), Harness::ClaudeCode))
        .collect();
    let waits: Vec<_> = sessions
        .iter()
        .map(|s| pending(call(s, s.wait()).unwrap()))
        .collect();
    let foreground = Request::HookLifecycle {
        root: f.settings.root.clone(),
        hook: Hook {
            session: "foreground".into(),
            agent: "main".into(),
            harness: Harness::ClaudeCode,
            action: Lifecycle::Open {
                origin: Origin::InTurn { primed: false },
                process: None,
            },
        },
    };
    let reply = socket::call(scratch, &pong, &foreground, end())
        .unwrap()
        .unwrap();
    assert!(matches!(
        LifecycleReply::decode(&reply),
        Ok(LifecycleReply::Opened(_))
    ));
    let first = &sessions[0];
    assert!(matches!(call(first, first.wait()), Err(Refusal::Busy)));
    f.service
        .event(
            &f.settings.root,
            &id,
            &first.hook(first.wait()),
            end(),
            |ctx, _| {
                hooks::drive::reserve(ctx)?.abandon();
                Ok(Miss)
            },
        )
        .unwrap();
    for (s, id) in sessions.iter().zip(waits) {
        let next = pending(call(s, Action::Poll(id.clone())).unwrap());
        assert!(next != id);
        assert!(matches!(
            call(s, Action::Cancel(next.clone())),
            Ok(Reply::Cancelled(_))
        ));
        assert!(matches!(s.call(Action::Poll(next)), Err(Refusal::Conflict)));
    }
    server.close().unwrap();
}

#[test]
fn timeout_touches_once_not_on_empty_polls_or_cancellation() {
    let f = Fixture::new();
    let id = f.register();
    let s = Session::new(&f, &id, "s", Harness::ClaudeCode);
    let before = s.contact();
    let wait = s.park();
    let next = pending(s.call(Action::Poll(wait)).unwrap());
    s.call(Action::Cancel(next)).unwrap();
    assert_eq!(before, s.contact());
    // Already pinned near the end of registration grace. Setup consumed
    // 9.9s of a 10.1s wait, not a fresh 10.1s of registered waiting.
    let wait = s
        .call(s.action(Event::Wait { timeout_ms: 10_100 }, 9_900))
        .unwrap();
    let Reply::Pending { wait, retry_ms } = wait else {
        panic!("expected bounded delay")
    };
    assert!((1..=200).contains(&retry_ms));
    thread::sleep(Duration::from_millis(201));
    assert!(matches!(
        s.call(Action::Poll(wait.clone())),
        Ok(Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        })
    ));
    let after = s.contact();
    assert!(after.0 > before.0 && after.1 == before.1);
    assert!(matches!(s.call(Action::Poll(wait)), Err(Refusal::Conflict)));
    assert_eq!(after, s.contact());
}

#[path = "idle/live.rs"]
mod live;

#[path = "idle/history.rs"]
mod history;
