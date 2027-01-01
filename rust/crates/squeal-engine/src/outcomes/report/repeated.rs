//! 032-1136. A missed run and a refusal of a completed run need different timers.
use super::*;

#[test]
fn only_a_completed_run_with_a_timed_rest_can_extend_it() {
    let file = TestFileRef::new("", "test.js");
    let selection = Selection::new(file.clone(), "key", vec![]);
    let ledger = Ledger::default();
    let mut report = Report {
        setup_report: None,
        end: End::Completed,
        loaded: None,
        start_moved: &[],
        outage: false,
        splits: false,
        epoch: 0,
        failure: None,
        files: [(
            file.clone(),
            Evidence {
                completed: true,
                ..Default::default()
            },
        )]
        .into(),
        environment: HashMap::new(),
    };
    let mut rest = Rest {
        previous: Retry::First(RestCause::ChangedInputs),
        runs: 4,
        next: Next::At(123),
        outside: vec![],
        listings: vec![],
        names: false,
        itself: false,
    };
    let mut words = Words::default();
    let cause = |report: &Report, rest: &Rest, words: &Words| {
        report
            .refusal(&selection, &ledger, &HashSet::new(), 0, rest, words)
            .1
    };
    assert_eq!(
        cause(&report, &rest, &words),
        Some(RestCause::ChangedInputs)
    );
    report.end = End::Crashed;
    assert_eq!(cause(&report, &rest, &words), None);
    report.end = End::Completed;
    report.files.get_mut(&file).unwrap().completed = false;
    assert_eq!(cause(&report, &rest, &words), None);
    report.files.get_mut(&file).unwrap().completed = true;
    words.starved = true;
    assert_eq!(cause(&report, &rest, &words), None);
    words.starved = false;
    words.loss = Some("lost".into());
    assert_eq!(cause(&report, &rest, &words), None);
    words.loss = None;
    rest.outside.push("elsewhere".into());
    assert_eq!(cause(&report, &rest, &words), None);
    rest.outside.clear();
    for next in [
        Next::Env,
        Next::Names,
        Next::Group {
            name: "suite".into(),
            commit: false,
        },
    ] {
        rest.next = next;
        assert_eq!(cause(&report, &rest, &words), None);
    }
}
