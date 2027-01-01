use super::*;

#[test]
fn shutdown_deadline_bounds_at_a_fixed_clock() {
    let now = 1_700_000_000_000_i64;
    let token = "ab".repeat(16);
    let parse = |expires: i64| {
        let body = array![1, VERSION, "clone", &token, expires, Value::Null];
        let (expires, _) = envelope(&body, "clone", &token)?;
        deadline_ms(expires - now)
    };
    assert_eq!(parse(now + 1).unwrap(), 1);
    assert_eq!(parse(now + 120_000).unwrap(), 120_000);
    for expires in [now - 1, now, now + 120_001, now + 121_000] {
        assert_eq!(
            parse(expires).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
}

#[test]
fn selection_names_are_bounded_even_before_framing() {
    // These bodies cannot fit on the socket. Exercise the decoded selection
    // separately so a transport rejection cannot hide a missing byte limit.
    let run = |extra: usize| {
        let token = "ab".repeat(16);
        let files = array![
            array!["", "x"],
            array!["é", "x".repeat(256 * 1024 - 3 + extra)]
        ];
        let params = array!["/root", &token, files, 1];
        let body = array![
            1,
            VERSION,
            "clone",
            &token,
            now_ms().unwrap() + 5000,
            params
        ];
        Request::decode(RUN, &body, "clone", &token)
    };
    assert!(matches!(run(0), Ok((Request::Run { .. }, _))));
    assert!(run(1).is_err());
}

#[test]
fn lifecycle_and_engine_actions_cannot_cross_routes() {
    let token = "ab".repeat(16);
    let decode = |tag, params| {
        let body = array![
            1,
            VERSION,
            "clone",
            &token,
            now_ms().unwrap() + 5000,
            params
        ];
        Request::decode(tag, &body, "clone", &token)
    };
    let end = array![1, "pi", "s", "main", array!["endSession", Value::Null]];
    let vote = array![
        1,
        "pi",
        "s",
        "main",
        array!["verdict", format!("r{token}"), true]
    ];
    assert!(decode(10, array!["/root", end.clone()]).is_ok());
    assert!(decode(9, array!["/root", &token, vote.clone()]).is_ok());
    assert!(decode(10, array!["/root", vote.clone()]).is_err());
    assert!(decode(9, array!["/root", &token, end.clone()]).is_err());
    assert!(decode(9, array!["/root", vote.clone()]).is_err());
    assert!(decode(9, array!["/root", "BAD", vote]).is_err());
    assert!(decode(10, array!["/root", &token, end]).is_err());
}

#[test]
fn a_verdict_must_echo_the_exact_report_and_vote() {
    use squeal_hooks::{Action, Reply, ReportId};
    let report = ReportId(format!("r{}", "ab".repeat(16)));
    let expected = Expected::Control(Action::Verdict {
        report: report.clone(),
        accepted: false,
    });
    let ack = |report, accepted| {
        expected.validate(&Reply::Verdict { report, accepted }.encode().unwrap())
    };
    assert!(ack(report.clone(), false).is_ok());
    assert!(ack(report, true).is_err());
    assert!(ack(ReportId(format!("r{}", "cd".repeat(16))), false).is_err());
}

#[test]
fn pi_evidence_cannot_cross_hosts_or_reinclude_a_handed_header() {
    use crate::socket::Refusal;
    use squeal_hooks::{
        Action, Answer, Event, Generation, Harness, PiRegistration, Prepare, Reply, ReportId,
        WaitId,
    };
    let pin = Generation(format!("g{}", "ab".repeat(16)));
    let prepare = |generation| {
        Box::new(Prepare {
            generation: Some(generation),
            started_ms: 0,
            process: None,
            command: "squeal".into(),
            skill: None,
            event: Event::Wait { timeout_ms: 100 },
        })
    };
    let check = |harness, action| {
        let expected = Expected::for_request(&Request::Hook {
            root: "/root".into(),
            registration: "ef".repeat(16),
            hook: Hook {
                harness,
                session: "s".into(),
                agent: "main".into(),
                action,
            },
        });
        expected.validate(
            &Reply::PiAnswer {
                generation: pin.clone(),
                report: Some(ReportId(format!("r{}", "cd".repeat(16)))),
                answer: Answer::Text(Some("header and news".into())),
                registration: PiRegistration::Included,
            }
            .encode()
            .unwrap(),
        )
    };
    let poll = Action::Poll(WaitId(format!("w{}", "12".repeat(16))));
    for harness in [Harness::OpenCode, Harness::ClaudeCode] {
        assert_eq!(
            check(harness, Action::Prepare(prepare(pin.clone()))),
            Err(Refusal::Invalid)
        );
        assert_eq!(check(harness, poll.clone()), Err(Refusal::Invalid));
    }
    let other = Generation(format!("g{}", "cd".repeat(16)));
    assert_eq!(
        check(Harness::Pi, Action::Prepare(prepare(other))),
        Err(Refusal::Invalid)
    );
    assert_eq!(
        check(Harness::Pi, Action::PrepareHanded(prepare(pin.clone()))),
        Err(Refusal::Invalid)
    );
    let mut kept = prepare(pin.clone());
    kept.event = Event::Start {
        source: Some("reload".into()),
    };
    assert_eq!(
        check(Harness::Pi, Action::PrepareKept(kept)),
        Err(Refusal::Invalid)
    );
    assert!(check(Harness::Pi, Action::Prepare(prepare(pin.clone()))).is_ok());
}

#[test]
fn renewal_matches_only_the_original_unhanded_shim_prepare_and_event() {
    use squeal_hooks::{
        Action, Answer, Event, Generation, Harness::*, Prepare, Reply, ReportId, WaitId,
    };
    let prior = Generation(format!("g{}", "ab".repeat(16)));
    let next = Generation(format!("g{}", "cd".repeat(16)));
    let check = |harness, action, answer| {
        let expected = Expected::for_request(&Request::Hook {
            root: "/root".into(),
            registration: "ef".repeat(16),
            hook: Hook {
                harness,
                session: "s".into(),
                agent: "main".into(),
                action,
            },
        });
        expected
            .validate(
                &Reply::Renewed {
                    prior: prior.clone(),
                    generation: next.clone(),
                    report: ReportId(format!("r{}", "34".repeat(16))),
                    answer,
                }
                .encode()
                .unwrap(),
            )
            .is_ok()
    };
    let prepare = |event, generation| {
        Box::new(Prepare {
            generation,
            started_ms: 0,
            process: None,
            command: "squeal".into(),
            skill: None,
            event,
        })
    };
    let direct = |event| Action::Prepare(prepare(event, Some(prior.clone())));
    let run = Answer::Run {
        primer: None,
        news: Some("header".into()),
    };
    let text = Answer::Text(Some("header".into()));
    let delta = Answer::Delta {
        text: Some("header".into()),
        stop_wait_ms: None,
        primer: None,
    };
    let boundary = Event::Boundary {
        edited: true,
        primed: false,
    };
    let prompt = Event::Prompt { interactive: true };
    assert!(check(Pi, direct(Event::Run), run.clone()));
    assert!(check(Pi, direct(boundary.clone()), text.clone()));
    assert!(check(OpenCode, direct(prompt.clone()), delta.clone()));
    assert!(check(
        OpenCode,
        direct(Event::After {
            tool: "write".into(),
            primer: false
        }),
        delta.clone()
    ));
    assert!(!check(ClaudeCode, direct(prompt.clone()), delta.clone()));
    assert!(!check(Codex, direct(prompt.clone()), delta.clone()));
    assert!(!check(
        OpenCode,
        direct(Event::Prompt { interactive: false }),
        delta.clone()
    ));
    assert!(!check(OpenCode, direct(prompt), run.clone()));
    assert!(!check(Pi, direct(boundary), run.clone()));
    assert!(!check(Pi, direct(Event::Run), text.clone()));
    assert!(!check(
        Pi,
        direct(Event::Wait { timeout_ms: 100 }),
        text.clone()
    ));
    assert!(!check(
        Pi,
        Action::Poll(WaitId(format!("w{}", "12".repeat(16)))),
        text
    ));
    for action in [
        Action::PrepareHanded(prepare(Event::Run, Some(prior.clone()))),
        Action::Prepare(prepare(Event::Run, None)),
        Action::Prepare(prepare(Event::Run, Some(next.clone()))),
    ] {
        assert!(!check(Pi, action, run.clone()));
    }
}

#[test]
fn kept_requires_a_main_compact_or_reload_open() {
    use squeal_hooks::{Generation, LifecycleReply};
    let kept = LifecycleReply::Kept(Generation(format!("g{}", "ab".repeat(16))))
        .encode()
        .unwrap();
    for (h, agent, action, valid) in [
        (
            "claude-code",
            "main",
            array!["open", Value::Null, array!["start", "compact"]],
            true,
        ),
        (
            "pi",
            "main",
            array!["open", Value::Null, array!["start", "reload"]],
            true,
        ),
        (
            "codex",
            "child",
            array!["open", Value::Null, array!["start", "compact"]],
            false,
        ),
        (
            "pi",
            "main",
            array!["open", Value::Null, array!["start", "resume"]],
            false,
        ),
        (
            "opencode",
            "main",
            array!["open", Value::Null, array!["register"]],
            false,
        ),
        (
            "codex",
            "main",
            array!["open", Value::Null, array!["inTurn", false]],
            false,
        ),
        ("pi", "main", array!["endSession", Value::Null], false),
    ] {
        let hook = Hook::decode_lifecycle(&array![1, h, "s", agent, action]).unwrap();
        let expected = Expected::for_request(&Request::HookLifecycle {
            root: "/root".into(),
            hook,
        });
        assert_eq!(expected.validate(&kept).is_ok(), valid);
    }
}

#[test]
fn move_up_round_trips_keys_and_is_bounded() {
    use crate::socket::Explicit;
    let files = vec![
        (TestFileRef::new("app", "a.test.mjs"), "k1".to_owned()),
        (TestFileRef::new("", "b.test.mjs"), "k2".to_owned()),
    ];
    let action = |revision, files: Vec<(TestFileRef, String)>, release| Explicit::MoveUp {
        revision,
        files,
        release,
    };
    let encoded = explicit::encode(&action(7, files.clone(), true)).unwrap();
    let Explicit::MoveUp {
        revision,
        files: back,
        release,
    } = explicit::decode(&encoded).unwrap()
    else {
        panic!("expected a move-up request")
    };
    assert_eq!((revision, &back, release), (7, &files, true));
    // A release alone is meaningful; nothing at all is not.
    assert!(explicit::encode(&action(7, vec![], true)).is_ok());
    let keyed = |path: &str, key: &str| vec![(TestFileRef::new("", path), key.to_owned())];
    for (revision, bad, release) in [
        (7, vec![], false),
        (-1, keyed("a.test.mjs", "k"), false),
        (7, keyed("../x.test.mjs", "k"), false),
        (7, keyed("a.test.mjs", ""), false),
        (7, keyed("a.test.mjs", &"k".repeat(4097)), false),
    ] {
        assert!(explicit::encode(&action(revision, bad, release)).is_err());
    }
    let over = (0..65)
        .map(|i| {
            (
                TestFileRef::new("", format!("t{i}.test.mjs")),
                "k".to_owned(),
            )
        })
        .collect::<Vec<_>>();
    assert!(explicit::encode(&action(7, over.clone(), false)).is_err());
    // A hostile frame is refused on decode too, not only by the encoder.
    let mut raw = explicit::encode(&action(7, keyed("a.test.mjs", "k"), false)).unwrap();
    if let Value::Array(parts) = &mut raw {
        parts[3] = Value::Array(
            over.iter()
                .map(|(f, k)| squeal_json::array![&f.project, &f.path, k])
                .collect(),
        );
    }
    assert!(explicit::decode(&raw).is_err());
}

#[test]
fn a_question_for_held_files_round_trips_and_is_bounded() {
    use crate::socket::Explicit;
    let keyed = |n: usize, key: &str| {
        (0..n)
            .map(|i| {
                (
                    TestFileRef::new("app", format!("t{i}.test.mjs")),
                    key.into(),
                )
            })
            .collect::<Vec<_>>()
    };
    let ask = |revision, files| Explicit::Holding { revision, files };
    let encoded = explicit::encode(&ask(7, keyed(2, "k"))).unwrap();
    let Explicit::Holding { revision, files } = explicit::decode(&encoded).unwrap() else {
        panic!("expected a question for held files")
    };
    assert_eq!((revision, files), (7, keyed(2, "k")));
    // Asked about no file, it says whether a look can prove anything now.
    let encoded = explicit::encode(&ask(7, vec![])).unwrap();
    let asked = explicit::decode(&encoded).unwrap();
    assert!(matches!(asked, Explicit::Holding { revision: 7, files } if files.is_empty()));
    for (revision, bad) in [
        (-1, vec![]),
        (-1, keyed(1, "k")),
        (7, keyed(1, "")),
        (7, keyed(65, "k")),
    ] {
        assert!(explicit::encode(&ask(revision, bad)).is_err());
    }
}

/// 032-1336: the clock goes on while the packet is made. That the time is over then is no
/// fault of the request, and who asks again until its own limit tells these two apart.
#[test]
fn a_request_whose_time_ends_while_it_is_written_timed_out() {
    use std::time::Duration;
    let token = "ab".repeat(16);
    let status = Request::Status {
        root: "/root".into(),
        registration: token.clone(),
        files: false,
    };
    let (start, mut over) = (Instant::now(), 0);
    while over < 20 && start.elapsed() < Duration::from_secs(5) {
        let end = Instant::now() + Duration::from_micros(1050);
        if let Err(e) = status.packet("clone", &token, end) {
            // Well before the limit, so it is not the look at the time before it.
            over += i32::from(end > Instant::now() + Duration::from_micros(200));
            assert_eq!(e.kind(), io::ErrorKind::TimedOut, "{e}");
        }
    }
    assert!(over > 0, "the clock never went on meanwhile");
}
