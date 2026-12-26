use super::{Outcome, batch};

// One worker, one controller. Each writes phases in order to the same log.
const B: &str = r#"{"nodeid":"b.py::b","path":"/repo/b.py"}"#;
fn log(sequence: &str) -> String {
    let mut input = format!(
        r#"{{"type":"start"}}
{{"type":"start"}}
{{"type":"collected","items":[{B}]}}
"#
    );
    for key in sequence.split_whitespace() {
        let (when, outcome) = match key {
            "s" | "S" => ("setup", "passed"),
            "r" => ("call", "rerun"),
            "p" | "P" => ("call", "passed"),
            "f" | "F" => ("call", "failed"),
            "t" | "T" => ("teardown", "passed"),
            _ => panic!("{key}"),
        };
        input.push_str(&format!(
            r#"{{"type":"phase","nodeid":"b.py::b","when":"{when}","outcome":"{outcome}","duration":0.001,"longrepr":"E   {key}"}}
"#
        ));
    }
    let exit = usize::from(sequence.contains('f'));
    input.push_str(&format!("{{\"type\":\"session\",\"exitstatus\":{exit}}}\n").repeat(2));
    input
}

#[test]
fn matching_copies_count_once_with_or_without_a_retry() {
    for (sequence, expected, duration) in [
        ("s s f t f t", Outcome::Fail, 3),
        ("s s p p p p p p t t", Outcome::Pass, 5),
        ("s s p p f f F F t t", Outcome::Fail, 5),
        ("s s r r t t p p S S p p T T", Outcome::Pass, 7),
        ("s r s t S r t f S T f T", Outcome::Fail, 6),
        ("s s r r t S t S p p T T", Outcome::Pass, 6),
    ] {
        let report = batch(&log(sequence));
        assert!(report.multiple_reporters);
        assert!(!report.unmatched_failure, "{sequence}");
        let file = &report.completed[1];
        assert_eq!(file.results.len(), 1);
        assert_eq!(file.results[0].outcome, expected);
        assert_eq!(file.duration_ms, duration);
    }
}

fn no_result(input: &str) {
    let report = batch(input);
    assert!(
        report.completed.iter().all(|f| f.results.is_empty()),
        "{input}"
    );
}

#[test]
fn never_piece_a_pass_together_from_disagreeing_or_cut_copies() {
    for sequence in [
        "s s p p P t p p p t", // disagree on the last call
        "s s p p P t p P p t", // calls out of order
        "s s p p t T", // same outcome, different report
        "s s p t t p", // same fields in a different order
        "s s r r t t S S f F T T",
        "s s r r t t S S p f T T",
        "s r t S p s r t",       // no final teardown in either stream
        "s s r r t t S S p p T", // only one final teardown
        "s s t t",               // both missing a call
    ] {
        no_result(&log(sequence));
    }
}

#[test]
fn copies_need_a_whole_session_and_one_unique_item() {
    let input = log("s s p p t t");
    no_result(input.trim_end().rsplit_once('\n').unwrap().0);
    let extra = input.replace("b.py::b", "b.py::other");
    let mut stray = input.clone();
    for line in extra.lines().filter(|line| line.contains("phase")) {
        stray.push_str(line);
        stray.push('\n');
    }
    no_result(&stray);
    no_result(&stray.replace(B, &format!("{B},{B}")));
    no_result(&input.replace(B, r#"{"nodeid":"b.py::other","path":"/repo/b.py"}"#));
    no_result(&format!("{input}{{\"type\":\"collected\",\"items\":[]}}\n"));
    let failed = log("s s f f t t");
    no_result(failed.split_once('\n').unwrap().1);
}

#[test]
fn identical_unittest_subtests_can_arrive_before_either_copy_of_the_outer_call() {
    // Two zero-duration subtest reports (p) are identical, unlike the outer call (P).
    for sequence in [
        "s s p p P t p p P t",
        "s s p p p P t p P t",
        "s p p s p P p P t t",
        "s p p P t s p p P t",
    ] {
        let report = batch(&log(sequence));
        assert_eq!(report.completed.len(), 2, "{sequence}");
        let b = &report.completed[1];
        assert_eq!(b.results[0].outcome, Outcome::Pass);
        assert_eq!(b.duration_ms, 5);
    }
}
