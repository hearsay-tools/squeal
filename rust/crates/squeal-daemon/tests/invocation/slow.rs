//! Controlled private child. Exercise the real Admission, pair and control routes.
use super::*;
use rustix::process::{Pid, WaitOptions, waitpid};
use socket::pair::ENTRY;
use squeal_hooks::Event;
use squeal_json::{Value, array};
use std::os::unix::net::UnixDatagram;

fn fixture(case: &str) -> Fixture {
    let mut f = Fixture::new();
    f.name = "stop-slow";
    f.pin = None;
    let root = Path::new(&f.at.root);
    symlink(env::current_exe().unwrap(), root.join("suite")).unwrap();
    fs::write(root.join("case"), case).unwrap();
    let dev = root.join("dev");
    fs::write(
        &dev,
        "#!/bin/sh\nexec \"$2/suite\" --exact join::private::slow::child -- \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(dev, fs::Permissions::from_mode(0o700)).unwrap();
    f
}

#[test]
fn child() {
    let args: Vec<_> = env::args().skip_while(|a| a != ENTRY).collect();
    if args.is_empty() {
        return;
    }
    let [_, anchor, _, nonce, _] = &args[..] else {
        panic!()
    };
    let root = Path::new(anchor);
    let scratch = Scratch::open(root).unwrap();
    let mut stream = UnixStream::from(io::stdin().as_fd().try_clone_to_owned().unwrap());
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let first = read(&mut stream, &scratch, nonce);
    let Request::Native {
        settings,
        op:
            Operation::Admit {
                engine: None,
                prior: Prior::Expected(stamp),
            },
        hook,
    } = &first
    else {
        panic!()
    };
    assert!(stamp.generation == generation() && stamp.turn == 8 && stamp.leave.is_none());
    assert!(hook.agent == "main" && hook.session == "s");
    assert!(
        matches!(&hook.action, Action::Prepare(p) if p.generation.is_none() && p.started_ms == 123 && matches!(p.event, Event::StopSlow { guarded: false }))
    );
    let mut trace = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(root.join("trace"))
        .unwrap();
    trace.write_all(b"start").unwrap();
    let case = fs::read_to_string(root.join("case")).unwrap();
    if case == "stall" {
        // Signal receipt out of band: the pair must not see even a reply header.
        UnixDatagram::unbound()
            .unwrap()
            .send_to(&std::process::id().to_ne_bytes(), root.join("received"))
            .unwrap();
        if stream.read(&mut [0]).unwrap() != 0 {
            trace.write_all(b":unexpected-frame").unwrap();
        }
        return;
    }
    if case == "lost" {
        return;
    }
    if let Some(owner) = case.strip_prefix("ready:") {
        let text = squeal_json::to_string(&array![
            "resumeSlow",
            nonce,
            owner,
            array![generation().0, "8", Value::Null],
            array!["ab".repeat(32), Value::Null, Value::Null, Value::Null]
        ]);
        stream
            .write_all(&(text.len() as u32).to_be_bytes())
            .unwrap();
        stream.write_all(text.as_bytes()).unwrap();
        assert_eq!(stream.read(&mut [0]).unwrap(), 0);
        return;
    }
    let send = |req: &Request, reply| {
        encode_reply(
            nonce,
            req,
            Ok(Envelope::Hook {
                route: Target::Private,
                reply,
            }),
        )
        .unwrap()
    };
    if case == "immediate" {
        let answer = Reply::Answer {
            generation: Some(generation()),
            report: None,
            answer: Answer::Silent,
        };
        stream.write_all(&send(&first, answer)).unwrap();
        assert_eq!(stream.read(&mut [0]).unwrap(), 0);
        return;
    }
    stream
        .write_all(&send(&first, held(Answer::Block("hold".into()))))
        .unwrap();
    let second = read(&mut stream, &scratch, nonce);
    let Request::Native {
        settings: s,
        op: Operation::PrivateVerdict,
        hook: h,
    } = &second
    else {
        panic!()
    };
    assert!(
        s == settings
            && *h
                == squeal_hooks::Hook {
                    action: voted(true),
                    ..hook.clone()
                }
    );
    assert_eq!(stream.read(&mut [0]).unwrap(), 0);
    trace.write_all(b":vote").unwrap();
    stream.write_all(&send(&second, verdict(true))).unwrap();
}

fn invoke(f: &Fixture) -> (Outcome, String, String) {
    let mut provider = native_provider(f, native::Target::Absent);
    let (mut reader, writer) = pipe().unwrap();
    let result = f.invoke(&mut provider, &writer, &writer);
    drop(writer);
    let mut text = String::new();
    reader.read_to_string(&mut text).unwrap();
    let trace = fs::read_to_string(Path::new(&f.at.root).join("trace")).unwrap();
    (result, text, trace)
}

#[test]
fn original_slow_and_vote_share_one_pair() {
    let (result, text, trace) = invoke(&fixture("private"));
    assert_eq!(text, r#"{"decision":"block","reason":"hold"}"#);
    assert_eq!(result.verdict, Some(true));
    assert_eq!(trace, "start:vote");
}

#[test]
fn lost_first_reply_is_not_silence_or_permission_to_retry() {
    for (case, expected) in [("immediate", Decision::Silent), ("lost", Decision::Miss)] {
        let (out, text, trace) = invoke(&fixture(case));
        assert_eq!(out.decision, expected);
        assert!(text.is_empty() && out.verdict.is_none());
        assert_eq!(trace, "start");
    }
}

#[test]
fn cancellation_stops_the_first_byte_wait_and_reaps_the_direct_child() {
    let f = fixture("stall");
    let received = UnixDatagram::bind(Path::new(&f.at.root).join("received")).unwrap();
    received.set_read_timeout(Some(f.budget)).unwrap();
    let flag = f.cancelled.clone();
    let cancel = std::thread::spawn(move || {
        let mut bytes = [0; 4];
        assert_eq!(received.recv(&mut bytes).unwrap(), bytes.len());
        let pid = Pid::from_raw(i32::from_ne_bytes(bytes)).unwrap();
        let now = Instant::now();
        flag.store(true, Ordering::Release);
        (pid, now)
    });
    let (out, text, trace) = invoke(&f);
    let returned = Instant::now();
    let (pid, cancelled) = cancel.join().unwrap();
    // Exclude fixture startup. Neither the ordinary 2 s pair timeout nor the
    // 5 s invocation deadline should be needed to interrupt this receive.
    let elapsed = returned.checked_duration_since(cancelled).unwrap();
    assert!(elapsed < Duration::from_secs(1), "{elapsed:?}");
    assert_eq!(out.decision, Decision::Miss);
    assert!(text.is_empty() && out.verdict.is_none());
    assert_eq!(trace, "start");
    assert_eq!(
        waitpid(Some(pid), WaitOptions::NOHANG).unwrap_err(),
        rustix::io::Errno::CHILD
    );
}

struct Controls {
    seen: Mutex<Vec<Action>>,
    resumed: AtomicBool,
    engine: bool,
    cancel: Option<Arc<AtomicBool>>,
}

impl Handler for Controls {
    fn handle(&self, req: Request, _: Instant) -> socket::Reply {
        let mut seen = self.seen.lock().unwrap();
        match req {
            Request::Native {
                op: op @ Operation::ResumeSlow { .. },
                hook,
                ..
            } => {
                assert!(!self.resumed.swap(true, Ordering::SeqCst));
                assert!(
                    matches!(&op, Operation::ResumeSlow {expected, ..} if expected.generation == generation() && expected.turn == 8)
                );
                assert!(
                    matches!(&hook.action, Action::Prepare(p) if p.started_ms == 123 && matches!(p.event, Event::StopSlow { guarded: false }))
                );
                let (route, reply) = if self.engine {
                    (Target::Engine("a".repeat(32)), pending(1))
                } else {
                    (Target::History(epoch()), held(Answer::Block("hold".into())))
                };
                Envelope::Hook { route, reply }.encode(&op, &hook)
            }
            Request::Native { op, hook, .. } if !self.engine => {
                assert!(matches!(&op, Operation::Control { epoch: id } if *id == epoch()));
                seen.push(hook.action.clone());
                Envelope::Hook {
                    route: Target::History(epoch()),
                    reply: verdict(true),
                }
                .encode(&op, &hook)
            }
            Request::Hook {
                registration, hook, ..
            } if self.engine => {
                assert_eq!(registration, "a".repeat(32));
                seen.push(hook.action);
                let next = match (seen.len(), &self.cancel) {
                    (1, Some(flag)) => {
                        flag.store(true, Ordering::Release);
                        pending(2)
                    }
                    (1, None) => held(Answer::Block("hold".into())),
                    (_, Some(_)) => Reply::Cancelled(wait(2)),
                    _ => verdict(true),
                };
                Ok(next.encode()?)
            }
            _ => panic!("second admission or crossed control"),
        }
    }
}

#[test]
fn resumed_engine_poll_rotation_cancel_and_terminal_history_vote_use_the_issuing_owner() {
    for (engine, cancel) in [(true, false), (true, true), (false, false)] {
        let f = fixture("");
        let peer = Arc::new(Controls {
            seen: Mutex::default(),
            resumed: AtomicBool::new(false),
            engine,
            cancel: cancel.then(|| f.cancelled.clone()),
        });
        let guard = ServerGuard::acquire(&f.scratch).unwrap();
        let (server, fake) = serve(&f, &guard, peer.clone());
        let root = Path::new(&f.at.root);
        fs::write(
            root.join("case"),
            format!("ready:{}", fake.0.owner.incarnation),
        )
        .unwrap();
        let (out, text, trace) = invoke(&f);
        server.close().unwrap();
        assert_eq!(trace, "start");
        assert!(peer.resumed.load(Ordering::Acquire));
        let seen = peer.seen.lock().unwrap();
        if cancel {
            assert!(text.is_empty() && out.verdict.is_none());
            assert!(*seen == [Action::Poll(wait(1)), Action::Cancel(wait(2))]);
        } else {
            assert_eq!(text, r#"{"decision":"block","reason":"hold"}"#);
            assert_eq!(out.verdict, Some(true));
            if engine {
                assert!(*seen == [Action::Poll(wait(1)), voted(true)]);
            } else {
                assert!(*seen == [voted(true)]);
            }
        }
    }
}
