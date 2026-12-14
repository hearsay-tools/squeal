use super::*;

#[test]
fn expired_handoff_issues_and_burns_once_without_a_receipt() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let (f, mut request) = setup();
    let Request::Native { hook, .. } = &mut request else {
        unreachable!()
    };
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.started_ms -= 3100;
    let (mut client, mut child) = UnixStream::pair().unwrap();
    client.set_nonblocking(true).unwrap();
    child.set_nonblocking(true).unwrap();
    let by = Instant::now() + LIMIT;
    client
        .write_all(&native::encode_request(&f.scratch, TOKEN, &request, by).unwrap())
        .unwrap();
    observe(&mut child, &f.scratch, TOKEN, by, Entry::capture().unwrap()).unwrap();
    let body = transport::read_body(&mut client, transport::MAX_REPLY, by).unwrap();
    assert!(matches!(
        native::decode_reply(TOKEN, &request, &body),
        Ok(Ok(native::Reply::Hook {
            route: Route::Private,
            reply: Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            }
        }))
    ));
    assert_eq!(evidence(&f), (true, 0));
}

#[test]
fn wrong_expected_or_no_required_group_cannot_issue() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for wrong in [false, true] {
        let (f, mut request) = setup();
        if wrong {
            let Request::Native {
                op:
                    Operation::Admit {
                        prior: Prior::Expected(stamp),
                        ..
                    },
                ..
            } = &mut request
            else {
                panic!()
            };
            stamp.turn += 1;
        } else {
            fs::write(f.settings.root.join("squeal.config.json"), "{}").unwrap();
        }
        let err = run(&f, &request, drop).err().unwrap();
        assert_eq!(
            err,
            if wrong {
                Refusal::Conflict
            } else {
                Refusal::Unavailable
            }
        );
        assert_eq!(evidence(&f), (false, 0));
    }
}

#[test]
fn terminal_hold_and_cancel_between_win_and_writer() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for cancel in [true, false] {
        let (f, request) = setup();
        group(&f, 0);
        handoff(&f, timestamp());
        let result = run(&f, &request, |peer| {
            if cancel {
                private::slow::before_effect(move || peer.shutdown(Shutdown::Write).unwrap())
            }
        });
        if cancel {
            assert!(matches!(result, Err(Refusal::Conflict)));
            assert_eq!(holds(&f), 0);
            assert_eq!(evidence(&f), (true, 1));
        } else {
            let ControlFlow::Break((frame, offer)) = result.unwrap() else {
                panic!()
            };
            let native::Reply::Hook {
                route: Route::Private,
                reply:
                    Reply::Answer {
                        answer: Answer::Block(text),
                        report,
                        ..
                    },
            } = native::decode_reply(TOKEN, &request, &frame[4..])
                .unwrap()
                .unwrap()
            else {
                panic!("expected a held answer")
            };
            assert!(text.as_str().unwrap().contains("x.test.mjs"));
            assert!(offer.is_some() && report.is_some());
            assert_eq!(holds(&f), 1);
            assert_eq!(evidence(&f), (true, 0));
        }
    }
}

#[test]
fn suspended_answer_accepts_only_the_vote_on_this_pair() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    for accepted in [false, true] {
        let (f, request) = setup();
        group(&f, 0);
        handoff(&f, timestamp());
        let (mut client, mut child) = UnixStream::pair().unwrap();
        child.set_nonblocking(true).unwrap();
        client.set_nonblocking(true).unwrap();
        let by = Instant::now() + LIMIT;
        let input = native::encode_request(&f.scratch, TOKEN, &request, by).unwrap();
        thread::scope(|s| {
            let observer =
                s.spawn(|| observe(&mut child, &f.scratch, TOKEN, by, Entry::capture().unwrap()));
            transport::write(&mut client, &input, by).unwrap();
            let body = transport::read_body(&mut client, transport::MAX_REPLY, by).unwrap();
            let native::Reply::Hook {
                route: Route::Private,
                reply:
                    Reply::Answer {
                        report: Some(report),
                        answer: Answer::Block(_),
                        ..
                    },
            } = native::decode_reply(TOKEN, &request, &body)
                .unwrap()
                .unwrap()
            else {
                panic!("no offered news")
            };
            assert!(
                f.scratch
                    .socket()
                    .unwrap()
                    .with_extension("suspended")
                    .exists()
            );
            assert_eq!(holds(&f), 1);
            let mut hook = prepare(&request).unwrap().0.clone();
            hook.action = Action::Verdict {
                report: report.clone(),
                accepted,
            };
            let vote = Request::Native {
                settings: f.settings.clone(),
                op: Operation::PrivateVerdict,
                hook,
            };
            let by = Instant::now() + LIMIT;
            transport::write(
                &mut client,
                &native::encode_request(&f.scratch, TOKEN, &vote, by).unwrap(),
                by,
            )
            .unwrap();
            client.shutdown(Shutdown::Write).unwrap();
            let body = transport::read_body(&mut client, transport::MAX_REPLY, by).unwrap();
            assert!(
                native::decode_reply(TOKEN, &vote, &body).unwrap().unwrap()
                    == native::Reply::Hook {
                        route: Route::Private,
                        reply: Reply::Verdict { report, accepted }
                    }
            );
            observer.join().unwrap().unwrap();
        });
        assert_eq!(holds(&f), 1);
        assert_eq!(evidence(&f), (true, 0));
    }
}
