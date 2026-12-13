use super::*;

struct Peer;
impl socket::Handler for Peer {
    fn handle(&self, _: Request, _: Instant) -> socket::Reply {
        unreachable!()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Case {
    Accept,
    Reject,
    Lost,
    Partial,
    Extra,
    Prepare,
    Settings,
    Environment,
    Session,
    Agent,
    Harness,
    Report,
    Token,
    Server,
    Expired,
    NoEof,
}

impl Fixture {
    fn exercise(&self, agent: &str, case: Case) {
        use Case::*;
        let (consumer, request) = self.register(agent);
        let (mut client, child) = streams();
        let packet = self.packet(&request, end());
        transport::write(&mut client, &packet, end()).unwrap();
        let result = thread::scope(|scope| {
            let handle = scope.spawn(|| self.child(child));
            let Native::Hook {
                reply: Reply::Answer {
                    report: Some(id), ..
                },
                ..
            } = self.reply(&mut client, &request)
            else {
                panic!("expected held report")
            };
            assert!(!self.scratch.socket().unwrap().exists());
            if case == Lost {
                drop(client);
                return handle.join().unwrap();
            }
            if case == Server {
                // A whole server lifetime fits between the reply and vote, even
                // with identical durable state when the verdict is received.
                let guard = ServerGuard::acquire(&self.scratch).unwrap();
                let server =
                    socket::Server::bind(&self.scratch, guard.lifetime_file(), Arc::new(Peer))
                        .unwrap();
                server.ready();
                assert!(socket::ping(&self.scratch, end()).is_ok());
                server.close().unwrap();
            }
            let mut settings = self.settings.clone();
            let Request::Native { hook: original, .. } = &request else {
                unreachable!()
            };
            let mut hook = original.clone();
            let mut report = id.clone();
            match case {
                Settings => settings.home.push("."),
                Environment => {
                    settings.env.insert("X".into(), "extra".into());
                }
                Session => hook.session = "other".into(),
                Agent => hook.agent = "different".into(),
                Harness => hook.harness = squeal_hooks::Harness::Codex,
                Report => report = ReportId(format!("r{}", "1".repeat(32))),
                _ => (),
            }
            let accepted = case != Reject;
            hook.action = Action::Verdict { report, accepted };
            let vote = Request::Native {
                settings,
                op: Operation::PrivateVerdict,
                hook,
            };
            let mut bytes = match case {
                Prepare => packet,
                Token => {
                    native::encode_request(&self.scratch, &"1".repeat(32), &vote, end()).unwrap()
                }
                Expired | NoEof => self.packet(&vote, Instant::now() + Duration::from_millis(40)),
                _ => self.packet(&vote, end()),
            };
            if case == Partial {
                bytes.truncate(4)
            }
            if case == Extra {
                bytes.extend_from_within(..)
            }
            if case == Expired {
                thread::sleep(Duration::from_millis(60));
            }
            transport::write(&mut client, &bytes, end()).unwrap();
            if case != NoEof {
                client.shutdown(Shutdown::Write).unwrap();
            }
            if matches!(case, Accept | Reject) {
                assert!(
                    self.reply(&mut client, &vote)
                        == Native::Hook {
                            route: Route::Private,
                            reply: Reply::Verdict {
                                report: id,
                                accepted
                            }
                        }
                );
            }
            handle.join().unwrap()
        });
        assert_eq!(result.is_ok(), matches!(case, Accept | Reject), "{case:?}");
        drop(ServerGuard::acquire(&self.scratch).unwrap());
        snapshot(&self.scratch, StoreKind::Main, |tx| {
            if case == Accept && agent != "main" {
                assert!(!consumer.current(tx)?);
            } else {
                assert!(consumer.current(tx)?);
                assert_eq!(
                    consumer
                        .read(tx, Slot::RegistrationOwed)?
                        .primer()
                        .is_some(),
                    case != Accept,
                    "{case:?}"
                );
                if agent != "main" {
                    assert!(consumer.leave_stamp(tx)?.is_some());
                }
            }
            Ok(())
        })
        .unwrap();
    }
}

#[test]
fn one_offer_one_same_pair_vote_and_no_other_effects() {
    if !isolated() {
        return;
    }
    use Case::*;
    let f = Fixture::new();
    for case in [
        Accept,
        Reject,
        Lost,
        Partial,
        Extra,
        Prepare,
        Settings,
        Environment,
        Session,
        Agent,
        Harness,
        Report,
        Token,
        Server,
        Expired,
        NoEof,
    ] {
        f.exercise("main", case);
    }
    f.exercise("child", Reject);
    f.exercise("child", Accept);
    terminal_only(&f);
}

// A fork from another libtest thread can keep the private flock alive
// between suspension and the next nonblocking acquisition (Wave 6 R3).
fn isolated() -> bool {
    const KEY: &str = "SQUEAL_TEST_PRIVATE_VOTES";
    if let Some(marker) = std::env::var_os(KEY) {
        std::fs::create_dir(marker).unwrap();
        return true;
    }
    let tmp = tempfile::tempdir().unwrap();
    let marker = tmp.path().join("ran");
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", thread::current().name().unwrap(), "--nocapture"])
        .env_clear()
        .env(KEY, &marker)
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("private votes timed out");
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(child.wait().unwrap().success() && marker.is_dir());
    false
}

// Even a Fast decision that could park on the service must not leak a
// token here. A terminal reply without a report needs no second packet.
fn terminal_only(f: &Fixture) {
    let (_, request) = f.register("child");
    let packet = f.packet(&request, end());
    for pending in [true, false] {
        let (mut client, mut child) = streams();
        transport::write(&mut client, &packet, end()).unwrap();
        serve(&mut child, &f.scratch, TOKEN, end(), |request, by| {
            private::prepare(
                &f.scratch,
                TOKEN,
                request,
                by,
                |scratch, settings, _, _, end| {
                    Ok(ControlFlow::Continue((
                        (),
                        Private::open(scratch, &settings.root, end).unwrap(),
                    )))
                },
                |ctx, _, _, ()| {
                    let reply = if pending {
                        Reply::Pending {
                            wait: squeal_hooks::WaitId(format!("w{TOKEN}")),
                            retry_ms: 1,
                        }
                    } else {
                        Reply::Answer {
                            generation: Some(ctx.pins.as_ref().unwrap().0.generation().clone()),
                            report: None,
                            answer: Answer::Silent,
                        }
                    };
                    Ok(Native::Hook {
                        route: Route::Private,
                        reply,
                    })
                },
            )
        })
        .unwrap();
        drop(ServerGuard::acquire(&f.scratch).unwrap());
        let bytes = transport::read_body(&mut client, transport::MAX_REPLY, end()).unwrap();
        let reply = native::decode_reply(TOKEN, &request, &bytes).unwrap();
        if pending {
            assert!(matches!(reply, Err(Refusal::Invalid)));
        } else {
            assert!(matches!(
                reply,
                Ok(Native::Hook {
                    reply: Reply::Answer { report: None, .. },
                    ..
                })
            ));
        }
    }
}
