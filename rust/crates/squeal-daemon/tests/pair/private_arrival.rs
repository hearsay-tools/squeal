use super::*;
use std::{
    os::unix::fs::PermissionsExt,
    sync::{Arc, mpsc},
};

#[test]
fn equal_ms_end_after_acceptance_invalidates_the_original_hold() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let (f, request) = setup();
    group(&f, 2000);
    let f = Arc::new(f);
    let at = timestamp();
    handoff(&f, at);
    let other = f.clone();
    pause(move || handoff(&other, at));
    assert!(run(&f, &request, drop).is_err());
    assert!(PAUSE.take().is_none());
    assert_eq!(evidence(&f), (true, 1));
    assert_eq!(holds(&f), 0);
}

struct NoCalls;
impl socket::Handler for NoCalls {
    fn handle(&self, _: Request, _: Instant) -> socket::Reply {
        panic!("no transfer or second Prepare")
    }
}

#[test]
fn ready_after_a_quiet_group_poll_keeps_the_spent_name_and_failed_git() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let (f, mut request) = setup();
    group(&f, 5000);
    let Request::Native { settings, .. } = &mut request else {
        unreachable!()
    };
    settings.git = settings.root.join("git-test");
    fs::write(&settings.git, "#!/bin/sh\necho once >> calls\nexit 1\n").unwrap();
    fs::set_permissions(&settings.git, fs::Permissions::from_mode(0o700)).unwrap();
    let f = Arc::new(f);
    let other = f.clone();
    let (go, start) = mpsc::channel();
    let (sent, id) = mpsc::channel();
    let (done, stop) = mpsc::channel();
    thread::scope(|s| {
        let clone = f.clone();
        let server = s.spawn(move || {
            // Wait through the whole observation, not just one entry.
            start.recv_timeout(OBSERVATION).unwrap();
            let guard = ServerGuard::acquire(&clone.scratch).unwrap();
            let server =
                socket::Server::bind(&clone.scratch, guard.lifetime_file(), Arc::new(NoCalls))
                    .unwrap();
            server.ready();
            sent.send(server.incarnation().to_owned()).unwrap();
            stop.recv_timeout(LIMIT).unwrap();
            server.close().unwrap();
        });
        let (expected, selected) = mpsc::channel();
        pause(move || {
            assert_eq!(evidence(&other), (true, 1));
            handoff(&other, timestamp());
            pause(move || {
                let witness = ServerGuard::acquire(&other.scratch)
                    .unwrap()
                    .suspend(&other.scratch)
                    .unwrap();
                pause(move || {
                    drop(witness.resume().unwrap());
                    go.send(()).unwrap();
                    expected.send(id.recv_timeout(LIMIT).unwrap()).unwrap();
                });
            });
        });
        let ControlFlow::Continue(arrived) = run(&f, &request, drop).unwrap() else {
            panic!("private completion after Ready")
        };
        assert_eq!(arrived.owner.incarnation, selected.try_recv().unwrap());
        assert!(arrived.local.deadline > Instant::now());
        let (_, issued, bytes) = arrived.freeze().unwrap();
        assert_eq!(&bytes[34..36], &[1, 2]); // 207: failed Git, Groups
        assert!(bytes.ends_with(b"suite"));
        let (_, _, prior) = prepare(&request).unwrap();
        assert!(prior == &Prior::Expected(issued.stamp));
        assert_eq!(
            fs::read_to_string(f.settings.root.join("calls")).unwrap(),
            "once\n"
        );
        assert_eq!(evidence(&f), (true, 1));
        done.send(()).unwrap();
        server.join().unwrap();
    });
}

#[test]
fn a_stop_during_group_wait_wakes_the_guarded_finish_but_invalid_evidence_refuses() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for valid in [false, true] {
        let (f, request) = setup();
        group(&f, 5000);
        handoff(&f, timestamp());
        let f = Arc::new(f);
        let other = f.clone();
        pause(move || {
            write(&other, move |tx, k| {
                let mark = if valid {
                    r#"{"at":5,"tree":null,"untilStart":true}"#
                } else {
                    "{}"
                };
                tx.execute(
                    "INSERT INTO meta VALUES('daemon-stopped:'||?,?)",
                    [&k.identity().worktree_id, mark],
                )
            });
            pause(|| panic!("presence change missed"));
        });
        let result = run(&f, &request, drop);
        assert!(PAUSE.take().is_some());
        assert_eq!(holds(&f), 0);
        if valid {
            let ControlFlow::Break((frame, None)) = result.unwrap() else {
                panic!("expected a silent terminal answer")
            };
            assert!(matches!(
                native::decode_reply(TOKEN, &request, &frame[4..]),
                Ok(Ok(native::Reply::Hook {
                    route: Route::Private,
                    reply: Reply::Answer {
                        answer: Answer::Silent,
                        ..
                    }
                }))
            ));
            assert_eq!(evidence(&f), (true, 0));
        } else {
            assert!(matches!(result, Err(Refusal::Unavailable)));
            assert_eq!(evidence(&f), (true, 1));
        }
    }
}
