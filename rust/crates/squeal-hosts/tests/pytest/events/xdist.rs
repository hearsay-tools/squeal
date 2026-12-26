use super::{Outcome, batch};

// The first process is the controller. Either process can log a phase first.
const B: &str = r#"{"nodeid":"b.py::b","path":"/repo/b.py"}"#;
fn log(sequence: &str) -> String {
    let mut input = format!(
        r#"{{"type":"start","pid":1}}
{{"type":"start","pid":2}}
{{"type":"collected","items":[{B}]}}
"#
    );
    for token in sequence.split_whitespace() {
        let (key, pid) = token.split_at(1);
        let (when, outcome) = match key {
            "s" | "S" => ("setup", "passed"),
            "r" => ("call", "rerun"),
            "p" | "P" => ("call", "passed"),
            "f" | "F" => ("call", "failed"),
            "t" | "T" => ("teardown", "passed"),
            _ => panic!("{key}"),
        };
        input.push_str(&format!(
            r#"{{"type":"phase","pid":{pid},"nodeid":"b.py::b","when":"{when}","outcome":"{outcome}","duration":0.001,"longrepr":"E   {key}"}}
"#
        ));
    }
    let exit = usize::from(sequence.contains('f'));
    for pid in [2, 1] {
        input.push_str(&format!(
            "{{\"type\":\"session\",\"pid\":{pid},\"exitstatus\":{exit}}}\n"
        ));
    }
    input
}

#[test]
fn matching_copies_count_once_with_or_without_a_retry() {
    for (sequence, expected, duration) in [
        ("s1 s2 f1 t1 f2 t2", Outcome::Fail, 3),
        ("s1 s2 p2 p1 p1 p2 p1 p2 t1 t2", Outcome::Pass, 5),
        ("s1 s2 p2 p1 f1 f2 F1 F2 t1 t2", Outcome::Fail, 5),
        (
            "s1 s2 r1 r2 t1 t2 p1 p2 S1 S2 p1 p2 T1 T2",
            Outcome::Pass,
            7,
        ),
        ("s1 r1 s2 t1 S1 r2 t2 f1 S2 T1 f2 T2", Outcome::Fail, 6),
        ("s1 s2 r1 r2 t1 S1 t2 S2 p2 p1 T2 T1", Outcome::Pass, 6),
        ("s1 s2 p1 p2 t1 t2 s1 s2 p1 p2 t1 t2", Outcome::Pass, 6),
        ("s1 s2 t1 t2 s1 s2 f1 f2 t1 t2", Outcome::Fail, 5),
        ("t2 s2 t1 p2 t2 s1 p1 t1", Outcome::Pass, 4),
        // Two zero-duration unittest subtest reports (p) are identical, unlike the outer call (P).
        ("s1 s2 p2 p2 P2 t2 p1 p1 P1 t1", Outcome::Pass, 5),
        ("s2 p2 s1 p2 P2 t2 p1 p1 P1 t1", Outcome::Pass, 5),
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

fn flaky_log(first_teardown: &str, final_call: &str) -> String {
    let mut input = format!(
        r#"{{"type":"start","pid":1}}
{{"type":"start","pid":2}}
{{"type":"collected","items":[{B}]}}
"#
    );
    for pid in [1, 2] {
        input.push_str(&format!(
            r#"{{"type":"phase","pid":{pid},"nodeid":"b.py::b","when":"setup","outcome":"passed","duration":0.001}}
{{"type":"phase","pid":{pid},"nodeid":"b.py::b","when":"call","outcome":"passed","subtest":true,"duration":0.001}}
{{"type":"phase","pid":{pid},"nodeid":"b.py::b","when":"teardown","outcome":"{first_teardown}","duration":0.001}}
{{"type":"phase","pid":{pid},"nodeid":"b.py::b","when":"setup","outcome":"passed","duration":0.001}}
{{"type":"phase","pid":{pid},"nodeid":"b.py::b","when":"call","outcome":"{final_call}","duration":0.001}}
{{"type":"phase","pid":{pid},"nodeid":"b.py::b","when":"teardown","outcome":"passed","duration":0.001}}
"#
        ));
    }
    let exit = usize::from(final_call == "failed");
    input.push_str(&format!(
        "{{\"type\":\"session\",\"pid\":1,\"exitstatus\":{exit}}}\n{{\"type\":\"session\",\"pid\":2,\"exitstatus\":{exit}}}\n"
    ));
    input
}

#[test]
fn mirrored_flaky_teardown_failure_keeps_the_final_failure() {
    let report = batch(&flaky_log("failed", "failed"));
    assert!(!report.unmatched_failure);
    let result = &report.completed[1].results[0];
    assert_eq!(result.outcome, Outcome::Fail);
    assert_eq!(result.errors.len(), 1);
}

#[test]
fn mirrored_flaky_passing_subtests_keep_a_passing_batch() {
    let report = batch(&flaky_log("passed", "passed"));
    assert!(!report.unmatched_failure);
    assert_eq!(report.completed[1].results[0].outcome, Outcome::Pass);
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
        "s1 s2 p1 p2 t1 T2",             // same outcome, different report
        "s1 s2 p2 p2 P2 t2 p1 P1 p1 t1", // same fields in a different order
        "s1 s2 r1 r2 t1 t2 S1 S2 f1 F2 T1 T2",
        "s1 s2 r1 r2 t1 t2 S1 S2 p1 f2 T1 T2",
        "s1 r1 t1 S1 p1 s2 r2 t2", // no final teardown in either stream
        "s1 s2 r1 r2 t1 t2 S1 S2 p1 p2 T1", // only one final teardown
        "s1 s2 t1 t2",             // both missing a call
        "s1 s2 p1 p1 t2 t2",       // two copies of each phase but neither process finished the item
        "s1 s1 p1 p1 t1 t1",       // no worker
        "s1 s3 p1 p3 t1 t3",       // unregistered worker
    ] {
        no_result(&log(sequence));
    }
}

#[test]
fn copies_need_a_whole_session_and_one_unique_item() {
    let input = log("s1 s2 p1 p2 t1 t2");
    no_result(input.trim_end().rsplit_once('\n').unwrap().0);
    let extra = input.replace("b.py::b", "b.py::other");
    let phases = extra
        .lines()
        .filter(|line| line.contains("phase"))
        .collect::<Vec<_>>()
        .join("\n");
    let stray = input.replacen(
        r#"{"type":"session""#,
        &format!("{phases}\n{{\"type\":\"session\""),
        1,
    );
    no_result(&stray);
    // Two distinct phase streams, but the same id twice in the collection.
    no_result(&stray.replace(B, &format!("{B},{B}")));
    no_result(&input.replace(B, r#"{"nodeid":"b.py::other","path":"/repo/b.py"}"#));
    no_result(&format!("{input}{{\"type\":\"collected\",\"items\":[]}}\n"));
}

#[test]
fn only_the_controller_and_one_worker_can_report_an_item() {
    let input = log("s1 s2 p1 p2 t1 t2");
    let three = format!(
        "{{\"type\":\"start\",\"pid\":3}}\n{input}{{\"type\":\"session\",\"pid\":3,\"exitstatus\":0}}\n"
    );
    no_result(&three); // two workers, no controller copy
    let split = log("s1 s2 p1 p3 t1 t2");
    let split = split.replace(
        r#"{"type":"start","pid":2}"#,
        r#"{"type":"start","pid":2}
{"type":"start","pid":3}"#,
    );
    let split = format!("{split}{{\"type\":\"session\",\"pid\":3,\"exitstatus\":0}}\n");
    no_result(&split); // no one worker reported the whole item
    no_result(
        &input
            .replace("\"phase\",\"pid\":2", "\"phase\"")
            .replace("\"phase\",\"pid\":1", "\"phase\""),
    );
    no_result(&input.replace("\"session\",\"pid\":2", "\"session\",\"pid\":1"));
    no_result(&input.replace("\"start\",\"pid\":2", "\"start\",\"pid\":1"));
    no_result(&input.replace("{\"type\":\"start\",\"pid\":2}\n", ""));
    no_result(&log("s1 p2 t1").replace("{\"type\":\"start\",\"pid\":2}\n", ""));
}

#[test]
fn each_pid_reports_phases_between_its_own_start_and_session() {
    let input = log("s1 s2 p1 p2 t1 t2");
    let start = "{\"type\":\"start\",\"pid\":2}\n";
    let end = "{\"type\":\"session\",\"pid\":2,\"exitstatus\":0}\n";
    no_result(
        &input
            .replace(start, "")
            .replace(end, &format!("{start}{end}")),
    );
    no_result(
        &input
            .replace(end, "")
            .replace(start, &format!("{start}{end}")),
    );
    no_result(&format!("{input}{end}"));
    no_result(&input.replace(start, &start.repeat(2)));
    no_result(
        &log("s1 p1 t1")
            .replace(",\"pid\":1", "")
            .replace(",\"pid\":2", ""),
    );
}

#[test]
fn a_failed_subtest_from_an_unknown_or_incomplete_stream_blocks_a_pass() {
    for sequence in ["s1 f42 p1 t1", "s1 f2 p1 t1", "s1 s2 f3 p1 p2 t1 t2"] {
        let report = batch(&log(sequence));
        assert!(report.unmatched_failure, "{sequence}");
        assert!(report.completed.is_empty());
    }
}
