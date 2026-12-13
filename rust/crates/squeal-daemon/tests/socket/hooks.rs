use super::protocol::{closed, raw, read, request};
use super::*;
use squeal_hooks::{
    Action, Harness, Hook, Lifecycle as Life, LifecycleReply, Reply as Answer, WaitId,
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
                    Action::Cancel(id) => Ok(Answer::Cancelled(id).encode()?),
                    Action::Poll(id) => Ok(Answer::Pending {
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
