use super::*;
use squeal_daemon::socket::native::encode_request;

fn pin(mut hook: Hook, generation: Generation, kept: bool) -> Hook {
    let Action::Prepare(mut p) = hook.action else {
        panic!()
    };
    p.generation = Some(generation);
    hook.action = if kept {
        Action::PrepareKept(p)
    } else {
        Action::Prepare(p)
    };
    hook
}

#[test]
fn exact_paired_generation_is_not_an_unpinned_renewal_or_a_turn_comparison() {
    let (tmp, scratch) = initialized();
    let settings = settings_for(tmp.path().canonicalize().unwrap().to_str().unwrap());
    let token = "ef".repeat(16);
    let valid = |op, hook| {
        encode_request(
            &scratch,
            &token,
            &Request::Native {
                settings: settings.clone(),
                op,
                hook,
            },
            soon(),
        )
        .is_ok()
    };
    let wait = prepare(Event::Wait { timeout_ms: 100 });
    let start = prepare(Event::Start {
        source: Some("compact".into()),
    });
    let paired = admit(Prior::Paired);
    let expected = admit(Prior::Expected(stamp(false)));
    let marked = admit(Prior::Expected(stamp(true)));
    let other = Generation(format!("g{}", "de".repeat(16)));
    for kept in [false, true] {
        let hook = pin(start.clone(), generation(), kept);
        assert!(valid(paired.clone(), hook.clone()));
        assert!(!valid(expected.clone(), hook.clone()));
        let answer = |g| {
            success(
                Route::History(history()),
                H::Answer {
                    generation: Some(g),
                    report: None,
                    answer: Answer::Context("text".into()),
                },
            )
        };
        assert!(answer(generation()).encode(&paired, &hook).is_ok());
        assert!(answer(other.clone()).encode(&paired, &hook).is_err());
        let held = success(
            Route::History(history()),
            H::Answer {
                generation: Some(generation()),
                report: Some(ReportId(format!("r{token}"))),
                answer: Answer::Context("header".into()),
            },
        );
        assert_eq!(held.encode(&paired, &hook).is_ok(), !kept);
    }
    assert!(valid(paired.clone(), pin(prompt(), generation(), false)));
    assert!(valid(expected.clone(), prompt()));
    assert!(valid(admit(Prior::Missing), prompt()));
    assert!(valid(
        expected.clone(),
        pin(wait.clone(), generation(), false)
    ));
    assert!(valid(
        marked.clone(),
        pin(child(false), generation(), false)
    ));
    let mut guarded = prepare(Event::StopSlow { guarded: true });
    guarded.harness = Harness::Antigravity;
    let mut pi = prepare(Event::Run);
    pi.harness = Harness::Pi;
    let mut oc = prompt();
    oc.harness = Harness::OpenCode;
    for (op, hook) in [
        (Op::Preflight, pi),
        (expected.clone(), oc),
        (
            Op::RecordWait {
                engine: None,
                expected: stamp(false),
            },
            guarded,
        ),
        (paired.clone(), start),
        (paired, pin(slow(), generation(), false)),
        (expected.clone(), pin(prompt(), generation(), false)),
        (expected.clone(), pin(wait, other.clone(), false)),
        (marked.clone(), pin(child(false), other.clone(), false)),
        (expected.clone(), child(false)),
        (marked, child(true)),
        (admit(Prior::Missing), slow()),
        (admit(Prior::Missing), pin(prompt(), generation(), false)),
    ] {
        assert!(!valid(op, hook));
    }
    let changed = success(
        Route::History(history()),
        H::Answer {
            generation: Some(other.clone()),
            report: None,
            answer: Answer::Silent,
        },
    );
    assert!(changed.encode(&expected, &prompt()).is_err());
    let renewal = success(
        Route::History(history()),
        H::Answer {
            generation: Some(other),
            report: Some(ReportId(format!("r{token}"))),
            answer: Answer::Context("header".into()),
        },
    );
    assert!(renewal.encode(&expected, &prompt()).is_ok());
    let mut huge = settings;
    huge.env
        .insert("X".into(), "x".repeat(256 * 1024 - 100).into());
    assert!(
        encode_request(
            &scratch,
            &token,
            &Request::Native {
                settings: huge,
                op: Op::Preflight,
                hook: prompt()
            },
            soon()
        )
        .is_err()
    );
}

#[test]
fn changed_route_family_control_or_stamp_is_not_confirmation() {
    let engine = "cd".repeat(16);
    let active = Op::Admit {
        engine: Some(engine.clone()),
        prior: Prior::Expected(stamp(false)),
    };
    let history_only = admit(Prior::Expected(stamp(false)));
    let check = |op: &Op, hook: &Hook, tag: &str, id: &str, reply: H| {
        let value = object! {"native" => array![tag,id,reply.encode().unwrap()]};
        Response::decode(op, hook, &value).is_ok()
    };
    let epoch = history();
    for wrong in [&epoch, "private", &"ef".repeat(16)] {
        assert!(!check(&active, &slow(), "admit", wrong, H::Miss));
    }
    for wrong in [&engine, "private", &epoch.to_uppercase()] {
        assert!(!check(&history_only, &slow(), "admit", wrong, H::Miss));
    }
    for answer in [
        Answer::Text(None),
        Answer::Continue("wrong host".into()),
        Answer::Context("wrong event".into()),
        Answer::Deny("no".into()),
    ] {
        assert!(!check(
            &active,
            &slow(),
            "admit",
            &engine,
            H::Answer {
                generation: Some(generation()),
                report: None,
                answer
            }
        ));
    }
    let old = WaitId(format!("w{engine}"));
    let mut poll = slow();
    poll.action = Action::Poll(old.clone());
    let control = Op::Control {
        epoch: epoch.clone(),
    };
    assert!(!check(&control, &poll, "control", &epoch, pending("cd")));
    assert!(!check(&control, &poll, "admit", &epoch, pending("ab")));
    assert!(!check(
        &control,
        &poll,
        "control",
        &format!("h{engine}"),
        pending("ab")
    ));
    poll.action = Action::Cancel(old);
    assert!(!check(
        &control,
        &poll,
        "control",
        &epoch,
        H::Cancelled(WaitId(format!("w{}", "ab".repeat(16))))
    ));
    for bad in [
        Value::Null,
        array![generation().0, "0", Value::Null],
        array![generation().0, "0", array![123, "EF".repeat(16)]],
        array![generation().0, "0", array![-1, &engine]],
        array![generation().0, "0", array![123, &engine, 0]],
    ] {
        let obj = object! {"native"=>array!["leave",false,bad]};
        assert!(
            Response::decode(
                &Op::Leave {
                    engine: None,
                    expected: stamp(false)
                },
                &child(false),
                &obj
            )
            .is_err()
        );
    }
    for s in [None, Some(stamp(true))] {
        assert!(
            Response::Prelude {
                eligible: false,
                stamp: s
            }
            .encode(
                &Op::RecordWait {
                    engine: None,
                    expected: stamp(false)
                },
                &slow()
            )
            .is_err()
        );
    }
    let changed = object! {"native"=>array!["preflight",true,Value::Null],"other"=>true};
    assert!(Response::decode(&Op::Preflight, &prompt(), &changed).is_err());
    let too_large = success(
        Route::Engine(engine),
        H::Answer {
            generation: Some(generation()),
            report: None,
            answer: Answer::Block("x".repeat(1024 * 1024).into()),
        },
    );
    assert_eq!(too_large.encode(&active, &slow()), Err(Refusal::TooLarge));
}

#[test]
fn suppressed_news_requires_the_original_marked_codex_child_even_after_poll() {
    let mut stop = child(false);
    stop.harness = Harness::Codex;
    let marked = admit(Prior::Expected(stamp(true)));
    let plain = admit(Prior::Expected(stamp(false)));
    let silent = |g| {
        success(
            Route::History(history()),
            H::Answer {
                generation: Some(g),
                report: Some(ReportId(format!("r{}", "cd".repeat(16)))),
                answer: Answer::Silent,
            },
        )
    };
    let reply = silent(generation());
    let control = Op::Control { epoch: history() };
    let mut poll = stop.clone();
    poll.action = Action::Poll(WaitId(format!("w{}", "ab".repeat(16))));
    let value = reply.encode(&control, &poll).unwrap();
    let terminal = Response::decode(&control, &poll, &value).unwrap();
    // A Poll carries no event or pin. Revalidate under the original admission.
    for hook in [stop.clone(), pin(stop.clone(), generation(), false)] {
        assert!(terminal.encode(&marked, &hook).is_ok());
        let wrong = silent(Generation(format!("g{}", "ef".repeat(16))));
        assert!(wrong.encode(&marked, &hook).is_err());
    }
    assert!(terminal.encode(&plain, &stop).is_err());
    let mut tool = prepare(Event::PostToolUse);
    tool.harness = Harness::Codex;
    tool.agent = stop.agent.clone();
    assert!(terminal.encode(&plain, &tool).is_err());
    assert!(terminal.encode(&marked, &child(false)).is_err());
    for mut hook in [
        child(true),
        slow(),
        prompt(),
        prepare(Event::Stop {
            active: true,
            guarded: false,
        }),
    ] {
        hook.harness = Harness::Codex;
        assert!(terminal.encode(&plain, &hook).is_err());
    }
    poll.harness = Harness::ClaudeCode;
    assert!(terminal.encode(&control, &poll).is_err());
    poll.harness = Harness::Codex;
    poll.agent = "main".into();
    assert!(terminal.encode(&control, &poll).is_err());
}
