use super::*;
use squeal_hooks::PiRegistration;

#[test]
fn no_consumer_ping_and_noninteractive_prompt_do_not_open() {
    let f = Fixture::new();
    let id = f.register();
    for (h, e, want) in [
        (Harness::Pi, Event::Ping, Answer::Silent),
        (Harness::OpenCode, Event::Ping, Answer::Pong),
        (
            Harness::ClaudeCode,
            Event::Prompt { interactive: false },
            Answer::Silent,
        ),
    ] {
        let hook = event(h, "main", None, e);
        assert!(
            call(&f, &id, hook).unwrap()
                == Reply::Answer {
                    generation: None,
                    report: None,
                    answer: want
                }
        );
    }
}

#[test]
fn missed_paired_prompt_repeats_once_in_turn_on_later_tool_not_on_pair() {
    for (h, prompt, tool) in [
        (
            Harness::ClaudeCode,
            Event::Prompt { interactive: true },
            Event::PostToolBatch { edited: false },
        ),
        (
            Harness::Codex,
            Event::Prompt { interactive: true },
            Event::PostToolUse,
        ),
        (
            Harness::Antigravity,
            Event::PreInvocation { first: true },
            Event::PreInvocation { first: false },
        ),
    ] {
        let f = Fixture::new();
        let id = f.register();
        let g = lifecycle(&f, h, "main", Origin::InTurn { primed: false });
        let first = event(h, "main", Some(g.clone()), prompt);
        let Reply::Answer {
            generation: Some(original),
            report: Some(r),
            answer: Answer::Context(text),
        } = call(&f, &id, first.clone()).unwrap()
        else {
            panic!("expected paired header")
        };
        assert!(original == g && text.as_str().unwrap().contains(header::OPENING));
        vote(&f, &id, &first, r, false);
        let next = event(h, "main", None, tool);
        let Reply::Answer {
            generation: Some(second),
            report: Some(r),
            answer: Answer::Context(text),
        } = call(&f, &id, next.clone()).unwrap()
        else {
            panic!("expected repeat")
        };
        assert!(second != g && text.as_str().unwrap().contains(header::OPENING));
        assert!(matches!(call(&f, &id, first), Err(Refusal::Conflict)));
        vote(&f, &id, &next, r, true);
        assert_eq!(owed(&f, "main"), None);
    }
}

#[test]
fn pi_unprimed_boundary_renews_twice_preserving_primer_and_rejects_stale_request() {
    let f = Fixture::new();
    let id = f.register();
    let first = event(
        Harness::Pi,
        "main",
        None,
        Event::Boundary {
            edited: false,
            primed: false,
        },
    );
    let Reply::PiAnswer {
        generation: mut g,
        report: Some(r),
        answer: Answer::Text(Some(text)),
        registration: PiRegistration::Included,
    } = call(&f, &id, first.clone()).unwrap()
    else {
        panic!("expected late registration")
    };
    assert!(text.as_str().unwrap().contains(header::OPENING));
    vote(&f, &id, &first, r, false);
    for (e, accepted) in [
        (Event::Run, false),
        (
            Event::Boundary {
                edited: true,
                primed: true,
            },
            true,
        ),
    ] {
        let next = event(Harness::Pi, "main", Some(g.clone()), e);
        let Reply::Renewed {
            prior,
            generation,
            report,
            answer,
        } = call(&f, &id, next.clone()).unwrap()
        else {
            panic!("expected renewed")
        };
        assert!(prior == g && generation != g);
        let text = match answer {
            Answer::Run {
                primer: Some(_),
                news: Some(text),
            } if !accepted => text,
            Answer::Text(Some(text)) if accepted => text,
            _ => panic!("wrong renewed family"),
        };
        assert!(text.as_str().unwrap().contains(header::OPENING));
        assert!(matches!(
            call(&f, &id, next.clone()),
            Err(Refusal::Conflict)
        ));
        vote(&f, &id, &next, report, accepted);
        g = generation;
    }
    assert_eq!(owed(&f, "main"), None);
}

#[test]
fn opencode_register_and_renew_return_only_requested_policy() {
    let f = Fixture::new();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"waitMs":45.25}}"#,
    )
    .unwrap();
    let id = f.register();
    let h = Harness::OpenCode;
    let mut g = lifecycle(&f, h, "child", Origin::Register);
    let first = event(h, "child", Some(g.clone()), Event::Register);
    let Reply::Answer {
        generation: Some(got),
        report: Some(r),
        answer:
            Answer::Register {
                registered: true,
                header: Some(_),
                primer: Some(_),
                stop_wait_ms: Some(45.25),
            },
    } = call(&f, &id, first.clone()).unwrap()
    else {
        panic!("register")
    };
    assert!(got == g);
    vote(&f, &id, &first, r, false);
    for (e, with_policy) in [
        (Event::Prompt { interactive: true }, true),
        (
            Event::After {
                tool: "read".into(),
                primer: false,
            },
            false,
        ),
    ] {
        let next = event(h, "child", Some(g.clone()), e);
        let Reply::Renewed {
            prior,
            generation,
            report,
            answer:
                Answer::Delta {
                    text: Some(_),
                    primer,
                    stop_wait_ms,
                },
        } = call(&f, &id, next.clone()).unwrap()
        else {
            panic!("expected renewed delta")
        };
        assert!(prior == g && generation != g);
        assert_eq!(primer.is_some(), with_policy);
        assert_eq!(stop_wait_ms, with_policy.then_some(45.25));
        vote(&f, &id, &next, report, !with_policy);
        g = generation;
    }
    assert_eq!(owed(&f, "child"), None);
}

#[test]
fn child_compact_is_a_fresh_registration_not_a_kept_main() {
    let f = Fixture::new();
    let id = f.register();
    let h = Harness::ClaudeCode;
    let source = Some(squeal_json::JsString::from("compact"));
    let old = lifecycle(&f, h, "child", Origin::Start { source: None });
    let g = lifecycle(
        &f,
        h,
        "child",
        Origin::Start {
            source: source.clone(),
        },
    );
    assert!(old != g);
    let hook = event(h, "child", Some(g.clone()), Event::SubagentStart { source });
    let Reply::Answer {
        generation: Some(registered),
        answer: Answer::Context(text),
        report: Some(r),
    } = call(&f, &id, hook.clone()).unwrap()
    else {
        panic!("expected a child header")
    };
    assert!(registered == g && text.as_str().unwrap().contains(header::OPENING));
    vote(&f, &id, &hook, r, true);
    assert_eq!(owed(&f, "child"), None);
}

#[test]
fn unpinned_shim_repeats_with_an_initial_pin_not_a_claim_about_the_prior() {
    let f = Fixture::new();
    let id = f.register();
    let h = Harness::Pi;
    let old = lifecycle(
        &f,
        h,
        "main",
        Origin::Start {
            source: Some("resume".into()),
        },
    );
    let hook = event(h, "main", None, Event::Run);
    // What no hook has shown is told on its own pin, a lost offer on a new one.
    for shown in [false, true] {
        let Reply::PiAnswer {
            generation,
            registration: PiRegistration::Included,
            report: Some(r),
            answer:
                Answer::Run {
                    primer: Some(_),
                    news: Some(text),
                },
        } = call(&f, &id, hook.clone()).unwrap()
        else {
            panic!("initial pin with a header")
        };
        assert_eq!(generation != old, shown);
        assert!(!text.as_str().unwrap().contains(header::OPENING));
        vote(&f, &id, &hook, r, shown);
    }
    assert_eq!(owed(&f, "main"), None);
}
