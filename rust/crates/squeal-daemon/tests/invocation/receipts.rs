use super::*;
use std::sync::atomic::Ordering;

#[test]
fn silence_is_not_a_miss_and_neither_votes() {
    let fixture = Fixture::new();
    for (reply, expected) in [
        (Reply::Miss, Decision::Miss),
        (
            Reply::Answer {
                generation: Some(generation()),
                report: None,
                answer: Answer::Silent,
            },
            Decision::Silent,
        ),
    ] {
        let peer = Arc::new(Peer(Mutex::default(), move |_| reply.clone()));
        let result = fixture.quiet(peer.clone());
        assert_eq!(result.decision, expected);
        assert_eq!(result.verdict, None);
        assert_eq!(peer.0.lock().unwrap().len(), 1);
    }
}

#[test]
fn wrong_answer_family_after_poll_and_held_silence_get_no_positive_receipt() {
    let fixture = Fixture::new();
    for answer in [
        Answer::Deny("not a wake".into()),
        Answer::Text(None),
        Answer::Silent,
    ] {
        let peer = Arc::new(Peer(Mutex::default(), move |step| match step {
            0 => pending(1),
            1 => held(answer.clone()),
            _ => verdict(false),
        }));
        let result = fixture.quiet(peer.clone());
        assert_eq!(result.decision, Decision::Miss);
        assert_eq!(result.verdict, Some(false));
        assert!(
            peer.0.lock().unwrap()[1..]
                == [
                    Action::Poll(wait(1)),
                    Action::Verdict {
                        report: report(),
                        accepted: false
                    }
                ]
        );
    }
}

#[test]
fn changed_consumer_on_poll_does_not_receive_a_vote() {
    let peer = Arc::new(Peer(Mutex::default(), |step| match step {
        0 => pending(1),
        _ => Reply::Answer {
            generation: Some(Generation(format!("g{}", "3".repeat(32)))),
            report: Some(report()),
            answer: Answer::Wake("wrong generation".into()),
        },
    }));
    let result = Fixture::new().quiet(peer.clone());
    assert_eq!(result.decision, Decision::Miss);
    assert_eq!(peer.0.lock().unwrap().len(), 2);
}

#[test]
fn cancellation_takes_only_the_latest_wait() {
    let fixture = Fixture::new();
    let cancelled = fixture.cancelled.clone();
    let peer = Arc::new(Peer(Mutex::default(), move |step| match step {
        0 => pending(1),
        1 => {
            cancelled.store(true, Ordering::Release);
            pending(2)
        }
        _ => Reply::Cancelled(wait(2)),
    }));
    let result = fixture.quiet(peer.clone());
    assert_eq!(result.decision, Decision::Miss);
    assert!(peer.0.lock().unwrap()[1..] == [Action::Poll(wait(1)), Action::Cancel(wait(2))]);
}

#[test]
fn waiter_exits_two_but_votes_no_on_epipe_or_partial_write_timeout() {
    for broken in [true, false] {
        let mut fixture = Fixture::new();
        fixture.options.write_ms = 40;
        let (reader, writer) = pipe().unwrap();
        let mut keep = (!broken).then_some(reader);
        let peer = Arc::new(Peer(Mutex::default(), move |step| match step {
            0 => held(Answer::Wake("!".repeat(256 * 1024).into())),
            _ => verdict(false),
        }));
        let result = fixture.run(peer.clone(), &writer, &writer);
        assert_eq!(result.exit, 2);
        assert_eq!(result.verdict, Some(false));
        assert!(
            peer.0.lock().unwrap()[1..]
                == [Action::Verdict {
                    report: report(),
                    accepted: false
                }]
        );
        drop(writer);
        if let Some(reader) = &mut keep {
            let mut prefix = vec![];
            reader.read_to_end(&mut prefix).unwrap();
            assert!(!prefix.is_empty() && prefix.len() < 256 * 1024);
        }
    }
}

#[test]
fn codex_stdout_is_complete_before_vote_and_a_missed_vote_is_not_replayed() {
    let mut fixture = Fixture::new();
    fixture.name = "pre-tool-use";
    fixture.options.harness = Harness::Codex;
    let (reader, writer) = pipe().unwrap();
    let (mut err, stderr) = pipe().unwrap();
    let reader = Arc::new(Mutex::new(reader));
    let observe = reader.clone();
    let (observed, when_voted) = std::sync::mpsc::channel();
    let expected=br#"{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"held"}}"#;
    let peer = Arc::new(Peer(Mutex::default(), move |step| match step {
        0 => held(Answer::Deny("held".into())),
        _ => {
            let reader = observe.lock().unwrap();
            observed
                .send(rustix::io::ioctl_fionread(&*reader).unwrap())
                .unwrap();
            Reply::Miss
        }
    }));
    let result = fixture.run(peer.clone(), &writer, &stderr);
    assert_eq!(result.exit, 0);
    assert_eq!(result.verdict, None);
    assert!(
        peer.0.lock().unwrap()[1..]
            == [Action::Verdict {
                report: report(),
                accepted: true
            }]
    );
    assert_eq!(when_voted.try_recv().unwrap() as usize, expected.len());
    drop((writer, stderr));
    let mut bytes = Vec::new();
    err.read_to_end(&mut bytes).unwrap();
    assert!(bytes.is_empty());
    reader.lock().unwrap().read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, expected);
}

#[test]
fn retired_registration_is_not_replaced_for_a_poll_or_cancel() {
    struct Retired(Mutex<Vec<(String, Action)>>);
    impl Handler for Retired {
        fn handle(&self, req: Request, _: Instant) -> socket::Reply {
            let Request::Hook {
                registration, hook, ..
            } = req
            else {
                panic!()
            };
            let mut seen = self.0.lock().unwrap();
            seen.push((registration, hook.action));
            if seen.len() == 1 {
                Ok(pending(1).encode().unwrap())
            } else {
                Err(socket::Refusal::Conflict)
            }
        }
    }
    let peer = Arc::new(Retired(Mutex::default()));
    let result = Fixture::new().quiet(peer.clone());
    assert_eq!(result.decision, Decision::Miss);
    let seen = peer.0.lock().unwrap();
    assert!(matches!(seen[0].1, Action::Prepare(_)));
    assert!(
        seen[1..]
            == [
                ("a".repeat(32), Action::Poll(wait(1))),
                ("a".repeat(32), Action::Cancel(wait(1)))
            ]
    );
}

#[test]
fn start_can_ensure_silently_without_a_prior_store_and_end_never_connects() {
    #[derive(Default)]
    struct Lifecycle(Vec<&'static str>);
    impl Provider for Lifecycle {
        fn connect(
            &mut self,
            call: &Call,
            entry: &Entry,
            by: Instant,
        ) -> Result<Option<Binding>, Fault> {
            assert!(matches!(call.event, squeal_hooks::Event::Start { .. }));
            assert_eq!(by, entry.deadline);
            self.0.push("start");
            Ok(None)
        }
        fn end_session(
            &mut self,
            input: &Input,
            locations: &[Location],
            _: &Entry,
        ) -> Result<(), Fault> {
            assert!(input.session == "s");
            assert_eq!(locations.len(), 1);
            self.0.push("end");
            Ok(())
        }
    }
    let mut f = Fixture::new();
    let mut lifecycle = Lifecycle::default();
    let (mut reader, w) = pipe().unwrap();
    f.name = "session-start";
    assert_eq!(f.invoke(&mut lifecycle, &w, &w).decision, Decision::Silent);
    f.name = "session-end";
    assert_eq!(f.invoke(&mut lifecycle, &w, &w).decision, Decision::Ended);
    drop(w);
    assert_eq!(reader.read(&mut [0]).unwrap(), 0);
    assert_eq!(lifecycle.0, ["start", "end"]);
}
