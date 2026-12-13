use super::*;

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
    assert!(check(Harness::Pi, Action::Prepare(prepare(pin.clone()))).is_ok());
}
