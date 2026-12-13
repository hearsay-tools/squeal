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
