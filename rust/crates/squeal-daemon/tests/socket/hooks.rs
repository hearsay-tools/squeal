use super::protocol::{closed, raw, read, request};
use super::*;
use squeal_hooks::{
    Action, Harness, Hook, Lifecycle as Life, LifecycleReply, Reply as HookReply, WaitId,
};
use squeal_json::array;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

fn pi<A>(action: A) -> Hook<A> {
    Hook {
        harness: Harness::Pi,
        session: "s".into(),
        agent: "main".into(),
        action,
    }
}
pub(super) fn end() -> Hook<Life> {
    pi(Life::EndSession { generation: None })
}
pub(super) fn cancel(root: &std::path::Path) -> Request {
    Request::Hook {
        root: root.into(),
        registration: "ef".repeat(16),
        hook: pi(Action::Cancel(WaitId(format!("w{}", "12".repeat(16))))),
    }
}

struct Routes(PathBuf, AtomicUsize);
impl Handler for Routes {
    fn handle(&self, req: Request, until: Instant) -> Reply {
        assert!(until > Instant::now());
        self.1.fetch_add(1, SeqCst);
        match req {
            Request::HookLifecycle { root, hook } if root == self.0 && hook == end() => {
                Ok(LifecycleReply::Ended(1).encode()?)
            }
            Request::Hook {
                root,
                registration,
                hook,
            } if root == self.0 => {
                if registration != "ef".repeat(16) {
                    return Err(Refusal::Conflict);
                }
                match hook.action {
                    Action::Cancel(id) => Ok(HookReply::Cancelled(id).encode()?),
                    Action::Poll(id) => Ok(HookReply::Pending {
                        wait: id,
                        retry_ms: 100,
                    }
                    .encode()?),
                    // A valid envelope on the wrong route must never reach the client.
                    _ => Ok(LifecycleReply::Ended(1).encode()?),
                }
            }
            _ => Err(Refusal::Invalid),
        }
    }
}

#[test]
fn polls_and_cancellation_use_independent_connections_and_exact_pins() {
    let (tmp, scratch, lock) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let service = Arc::new(Routes(root.clone(), AtomicUsize::new(0)));
    let server = Server::bind(&scratch, &lock, service.clone()).unwrap();
    server.ready();
    let owner = ping(&scratch, soon()).unwrap();
    let id = scratch.clone_id();
    let inc = server.incarnation();
    let wait = format!("w{}", "12".repeat(16));
    let poll = array![1, "pi", "s", "main", array!["poll", &wait]];
    let params = array![root.to_str().unwrap(), "ef".repeat(16), poll.clone()];
    let packet = |token: &str, ms, params| request(9, VERSION, id, token, ms, params);
    for data in [
        packet(&"ff".repeat(16), 3000, params.clone()),
        packet(inc, -1, params.clone()),
        packet(inc, 3000, array![root.to_str().unwrap(), poll.clone()]),
        packet(
            inc,
            3000,
            array![root.to_str().unwrap(), "EF".repeat(16), poll.clone()],
        ),
        packet(
            inc,
            3000,
            array![
                root.join(".").to_str().unwrap(),
                "ef".repeat(16),
                poll.clone()
            ],
        ),
        request(
            10,
            VERSION,
            id,
            inc,
            3000,
            array![root.to_str().unwrap(), poll],
        ),
    ] {
        let mut s = raw(&scratch);
        s.write_all(&data).unwrap();
        closed(&mut s);
    }
    assert_eq!(service.1.load(SeqCst), 0);
    let mut s = raw(&scratch);
    s.write_all(&packet(inc, 3000, params)).unwrap();
    assert_eq!(
        read(&mut s),
        array![
            1,
            inc,
            true,
            object! {"hook"=>array![1,"pending",&wait,100]}
        ]
    );
    closed(&mut s);
    let ask = |req| call(&scratch, &owner, &req, soon()).unwrap();
    assert_eq!(
        ask(cancel(&root)),
        Ok(object! {"hook"=>array![1,"cancelled",&wait]})
    );
    assert_eq!(
        ask(Request::HookLifecycle {
            root: root.clone(),
            hook: end()
        }),
        Ok(object! {"hook"=>array![1,"ended",1]})
    );
    let vote = |registration| Request::Hook {
        root: root.clone(),
        registration,
        hook: pi(Action::Verdict {
            report: squeal_hooks::ReportId(format!("r{}", "34".repeat(16))),
            accepted: true,
        }),
    };
    assert_eq!(ask(vote("ab".repeat(16))), Err(Refusal::Conflict));
    assert_eq!(ask(vote("ef".repeat(16))), Err(Refusal::Invalid));
    assert_eq!(service.1.load(SeqCst), 5);
    server.close().unwrap();
}

#[test]
fn one_private_call_under_the_guard_without_a_joinable_server() {
    use squeal_daemon::launch::ServerGuard;
    use squeal_hooks::{Generation, Origin};
    let (tmp, scratch) = initialized();
    let root = tmp.path().canonicalize().unwrap();
    let mut guard = ServerGuard::acquire(&scratch).unwrap();
    let socket = scratch.socket().unwrap();
    let open = pi(Life::Open {
        process: None,
        origin: Origin::InTurn { primed: true },
    });
    let generation = Generation(format!("g{}", "ab".repeat(16)));
    let mut calls = 0;
    let until = soon();
    let result = lifecycle_once(
        &scratch,
        &mut guard,
        &root,
        open.clone(),
        until,
        |path, hook, deadline| {
            calls += 1;
            assert_eq!(path, root);
            assert!(hook == open);
            assert!(deadline <= until && deadline > Instant::now());
            assert!(!socket.exists());
            assert!(ServerGuard::acquire(&scratch).is_err());
            Ok(LifecycleReply::Opened(generation.clone()))
        },
    )
    .unwrap()
    .unwrap();
    assert!(result == LifecycleReply::Opened(generation));
    assert_eq!(calls, 1);
    assert!(!socket.exists());
    assert!(ServerGuard::acquire(&scratch).is_err());
    let result = lifecycle_once(&scratch, &mut guard, &root, end(), soon(), |_, hook, _| {
        assert!(hook == end());
        Ok(LifecycleReply::Ended(1))
    })
    .unwrap()
    .unwrap();
    assert!(result == LifecycleReply::Ended(1));
    assert!(!socket.exists());
}

#[test]
fn private_call_requires_the_right_guard_an_absent_endpoint_and_time() {
    use squeal_daemon::launch::ServerGuard;
    let (tmp, scratch) = initialized();
    let (foreign, other) = initialized();
    let root = tmp.path().canonicalize().unwrap();
    let mut guard = ServerGuard::acquire(&scratch).unwrap();
    let mut wrong = ServerGuard::acquire(&other).unwrap();
    let refuse = |guard: &mut ServerGuard, path: &std::path::Path, deadline| {
        assert!(
            lifecycle_once(&scratch, guard, path, end(), deadline, |_, _, _| panic!(
                "dispatched"
            ))
            .is_err()
        );
    };
    refuse(&mut wrong, &root, soon());
    refuse(&mut guard, &foreign.path().canonicalize().unwrap(), soon());
    refuse(&mut guard, &root, Instant::now());
    // Even an extra descriptor for the same lock cannot bypass the listener check.
    let cloned = guard.lifetime_file().try_clone().unwrap();
    let server = Server::bind(&scratch, &cloned, Arc::new(Stub)).unwrap();
    refuse(&mut guard, &root, soon());
    server.ready();
    refuse(&mut guard, &root, soon());
    assert_eq!(
        ping(&scratch, soon()).unwrap().incarnation,
        server.incarnation()
    );
    server.close().unwrap();
}

#[test]
fn a_prepared_report_cannot_name_another_generation() {
    use squeal_hooks::{Event, Generation, Prepare, ReportId};
    struct PrepareReply;
    impl Handler for PrepareReply {
        fn handle(&self, _: Request, _: Instant) -> Reply {
            Ok(HookReply::Answer {
                generation: Some(Generation(format!("g{}", "ab".repeat(16)))),
                report: Some(ReportId(format!("r{}", "cd".repeat(16)))),
                answer: squeal_hooks::Answer::Report(Some("report".into())),
            }
            .encode()?)
        }
    }
    let (tmp, scratch, lock) = fixture();
    let server = Server::bind(&scratch, &lock, Arc::new(PrepareReply)).unwrap();
    server.ready();
    let owner = ping(&scratch, soon()).unwrap();
    let prepare = |generation| Request::Hook {
        root: tmp.path().canonicalize().unwrap(),
        registration: "ef".repeat(16),
        hook: pi(Action::Prepare(Box::new(Prepare {
            generation: Some(Generation(generation)),
            started_ms: 1000,
            process: None,
            command: "squeal".into(),
            skill: None,
            event: Event::Settle,
        }))),
    };
    let ask = |hex: &str| {
        call(
            &scratch,
            &owner,
            &prepare(format!("g{}", hex.repeat(16))),
            soon(),
        )
        .unwrap()
    };
    assert!(ask("ab").is_ok());
    assert!(matches!(ask("ef"), Err(Refusal::Invalid)));
    server.close().unwrap();
}
