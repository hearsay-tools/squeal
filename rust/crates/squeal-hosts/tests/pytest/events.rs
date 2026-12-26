use squeal_hosts::pytest::run::{Outcome, read_batch};
use squeal_json::to_string;
use std::path::Path;

#[test]
fn joined_phases_keep_utf16_and_scrub_only_the_own_counter() {
    let input = r#"{"type":"collected","items":[{"nodeid":"a.py::test_a","path":"/repo/a.py","name":"test_a"},{"nodeid":"b.py::test_b","path":"/repo/b.py"}]}
{"type":"phase","nodeid":"a.py::test_a","when":"call","duration":0.0025,"outcome":"failed","location":{"path":"a.py","line":1},"longrepr":"/repo/a.py:2: ValueError","crash":{"path":"/repo/help.py","line":5,"message":"ValueError: A\u001b[38:2:1:2:3mB\ud800 /scratch/0/test_a13/data2"}}
{"type":"phase","nodeid":"a.py::test_a","when":"teardown","duration":0.001,"outcome":"failed","longrepr":"E   RuntimeError: bye"}
{"type":"phase","nodeid":"b.py::test_b","when":"call","outcome":"passed"}
{"type":"ses"#;
    let report = batch(input);
    assert!(!report.session_finished);
    assert_eq!(report.completed.len(), 1);
    let a = &report.completed[0];
    assert_eq!(a.duration_ms, 4);
    let result = &a.results[0];
    assert_eq!(result.outcome, Outcome::Fail);
    assert_eq!(result.duration_ms, 3.5);
    assert_eq!(result.location.as_ref().unwrap().line, 2);
    assert_eq!(result.errors[0]["stack"], "a.py:2: ValueError");
    assert_eq!(result.errors[1]["message"], "[teardown] bye");
    let failure = result.failure.as_ref().unwrap();
    assert_eq!(
        to_string(&failure.fingerprint.clone().into()),
        r#""ValueError: AB\ud800 <basetemp>/test_a<n>/data2 @ help.py:5:1""#
    );
}

fn batch(input: &str) -> squeal_hosts::pytest::run::BatchReport {
    read_batch(
        Path::new("/repo"),
        Path::new("/repo"),
        Path::new("/tmp"),
        Path::new("/scratch/0"),
        &["a.py".into(), "b.py".into()],
        &Default::default(),
        input,
    )
}

fn shared_batch(input: &str) -> squeal_hosts::pytest::run::BatchReport {
    read_batch(
        Path::new("/repo"),
        Path::new("/repo"),
        Path::new("/tmp"),
        Path::new("/scratch/0"),
        &[
            "b.py".into(),
            "c.py".into(),
            "d.py".into(),
            "e.py".into(),
            "f.py".into(),
        ],
        &Default::default(),
        input,
    )
}

#[test]
fn no_results_before_collection_and_errors_are_not_passes() {
    assert!(
        batch(r#"{"type":"session","exitstatus":0}"#)
            .completed
            .is_empty()
    );
    let report = batch(
        r#"{"type":"collect","path":"/repo/a.py","outcome":"failed","longrepr":"bad\nE   ImportError: missing"}
{"type":"collect","path":"/repo/b.py","nodeid":"b.py","outcome":"skipped","hasItems":false,"longrepr":"no db"}
{"type":"collected","items":[]}"#,
    );
    let error = report.completed[0].file_error.as_ref().unwrap();
    assert_eq!(error.described.fingerprint, "ImportError: missing @ ?");
    assert_eq!(report.completed[1].skipped.as_ref().unwrap(), "no db");
}

#[test]
fn observations_follow_context_conftests_children_and_session_roots() {
    let report = batch(
        r#"{"type":"import","from":null,"to":"/repo/conftest.py"}
{"type":"import","from":"/repo/conftest.py","to":"/repo/helper.py"}
{"type":"import","from":null,"ctx":"/repo/a.py","to":"/repo/x.py"}
{"type":"import","from":"/repo/x.py","to":"/repo/a.py"}
{"type":"import","from":"/repo/boot.py","to":"/repo/plugin.py"}
{"type":"import","from":"/repo/a.py","to":"/repo/../outside"}
{"type":"spawned","ctx":"/repo/a.py","to":"/repo/tmp/tool.py"}
{"type":"written","ctx":"/repo/a.py","path":"/repo/tmp"}
{"type":"written","ctx":"/repo/a.py","path":"/repo/not-used"}
{"type":"collected","items":[]}"#,
    );
    let seen = report.completed[0].observed.as_ref().unwrap();
    assert_eq!(
        seen.paths,
        ["a.py", "conftest.py", "helper.py", "tmp/tool.py", "x.py"]
    );
    assert_eq!(seen.direct, ["tmp/tool.py"]);
    assert_eq!(seen.written, ["tmp"]);
    assert_eq!(report.session, ["boot.py", "plugin.py"]);
    assert_eq!(
        report.completed[1].observed.as_ref().unwrap().paths,
        ["b.py", "conftest.py", "helper.py"]
    );
}

#[test]
fn a_deselected_file_and_an_unreported_file_are_not_empty_passes() {
    let report = batch(
        r#"{"type":"collect","path":"/repo/a.py","nodeid":"a.py","outcome":"passed","hasItems":false}
{"type":"collect","path":"/repo/b.py","nodeid":"b.py","outcome":"passed","hasItems":false}
{"type":"deselected","nodeids":["b.py::test_one"]}
{"type":"collected","items":[]}
{"type":"session","exitstatus":5}"#,
    );
    assert_eq!(report.completed.len(), 2);
    assert!(report.completed[0].empty_collection);
    assert!(!report.completed[1].empty_collection);
    let cut = batch(
        r#"{"type":"collect","path":"/repo/a.py","nodeid":"a.py","outcome":"passed","hasItems":false}
{"type":"collected","items":[]}
{"type":"session","exitstatus":2}"#,
    );
    assert!(!cut.completed[0].empty_collection);
}

#[test]
fn a_nested_collector_can_have_items_even_if_the_module_has_none() {
    let report = batch(
        r#"{"type":"collect","path":"/repo/a.py","nodeid":"a.py","outcome":"passed","hasItems":false}
{"type":"collect","path":"/repo/a.py","nodeid":"a.py::SkippedClass","outcome":"skipped","hasItems":false}
{"type":"collect","path":"/repo/a.py","nodeid":"a.py::Test","outcome":"passed","hasItems":true}
{"type":"collected","items":[]}
{"type":"session","exitstatus":5}"#,
    );
    assert!(!report.completed[0].is_complete());
}

#[test]
fn a_cut_teardown_after_a_passing_call_is_not_a_pass() {
    let report = batch(
        r#"{"type":"collected","items":[{"nodeid":"a.py::a","path":"/repo/a.py"},{"nodeid":"b.py::b","path":"/repo/b.py"}]}
{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"passed"}
{"type":"phase","nodeid":"a.py::a","when":"teardown","outcome":"passed"}
{"type":"phase","nodeid":"b.py::b","when":"call","outcome":"passed"}
{"type":"phase","nodeid":"b.py::b","when":"teardown","outcome":"fai"#,
    );
    assert_eq!(report.completed.len(), 1);
    assert_eq!(report.completed[0].path, "a.py");
}

#[test]
fn a_failure_in_an_unfinished_file_still_needs_one_owner() {
    for (items, unmatched) in [
        ("", true),
        (r#",{"nodeid":"b.py::b","path":"/repo/b.py"}"#, false),
        (
            r#",{"nodeid":"b.py::b","path":"/repo/b.py"},{"nodeid":"b.py::b","path":"/repo/b.py"}"#,
            true,
        ),
    ] {
        let report = batch(&format!(
            r#"{{"type":"collected","items":[{{"nodeid":"a.py::a","path":"/repo/a.py"}}{items}]}}
{{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"passed"}}
{{"type":"phase","nodeid":"a.py::a","when":"teardown","outcome":"passed"}}
{{"type":"phase","nodeid":"b.py::b","when":"call","outcome":"failed"}}"#,
        ));
        assert_eq!(report.unmatched_failure, unmatched, "{items}");
    }
}

#[test]
fn a_collector_failure_can_belong_to_an_unfinished_file() {
    for (event, unmatched) in [
        (
            r#"{"type":"collect","path":"/repo/b.py","nodeid":"b.py::Test","outcome":"failed"}"#,
            false,
        ),
        (
            r#"{"type":"collect","path":"/repo/other.py","outcome":"failed"}"#,
            true,
        ),
        (
            r#"{"type":"phase","nodeid":"b.py::unknown","when":"call","outcome":"failed"}"#,
            true,
        ),
    ] {
        let report = batch(&format!(
            r#"{event}
{{"type":"collected","items":[{{"nodeid":"a.py::a","path":"/repo/a.py"}},{{"nodeid":"b.py::b","path":"/repo/b.py"}}]}}
{{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"passed"}}
{{"type":"phase","nodeid":"a.py::a","when":"teardown","outcome":"passed"}}"#,
        ));
        assert_eq!(report.unmatched_failure, unmatched, "{event}");
        assert_eq!(report.completed.len(), 1);
        assert_eq!(report.completed[0].path, "a.py");
    }
}

// pytest-rerunfailures can send the teardown of a discarded attempt even
// when the next attempt dies before it reports anything.
fn retried(sequence: &str) -> squeal_hosts::pytest::run::BatchReport {
    let mut input = String::from(
        r#"{"type":"collected","items":[{"nodeid":"a.py::a","path":"/repo/a.py"},{"nodeid":"b.py::b","path":"/repo/b.py"}]}
{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"passed"}
{"type":"phase","nodeid":"a.py::a","when":"teardown","outcome":"passed"}
"#,
    );
    for (n, raw) in sequence.split_whitespace().enumerate() {
        if raw.ends_with(".py") {
            input.push_str(&format!(
                "{{\"type\":\"import\",\"ctx\":\"/repo/b.py\",\"to\":\"/repo/{raw}\"}}\n"
            ));
            continue;
        }
        let subtest = raw.strip_prefix("sub:").is_some();
        let token = raw.strip_prefix("sub:").unwrap_or(raw);
        let (when, outcome) = token.split_once(':').unwrap();
        input.push_str(&format!(
            r#"{{"type":"phase","nodeid":"b.py::b","when":"{when}","outcome":"{outcome}","subtest":{subtest},"longrepr":"E   phase {n}","duration":0.001}}
"#
        ));
    }
    batch(&input)
}

#[test]
fn rerun_joins_only_the_final_attempt_but_keeps_all_inputs_and_time() {
    for retry in [
        "setup:passed call:rerun teardown:passed",
        "setup:rerun teardown:passed",
        "setup:passed call:passed teardown:rerun",
        "setup:passed call:rerun teardown:rerun",
        "setup:passed call:rerun", // older plugins omit the intermediate teardown
    ] {
        let report = retried(&format!(
            "early.py {retry} late.py setup:passed call:passed teardown:passed"
        ));
        assert_eq!(report.completed.len(), 2, "{retry}");
        let file = &report.completed[1];
        assert_eq!(file.results.len(), 1);
        assert_eq!(file.results[0].outcome, Outcome::Pass);
        assert!(file.results[0].errors.is_empty());
        assert_eq!(
            file.duration_ms,
            retry.split_whitespace().count() as u64 + 3
        );
        assert_eq!(
            file.observed.as_ref().unwrap().paths,
            ["b.py", "early.py", "late.py"]
        );
    }
}

#[test]
fn rerun_exhaustion_keeps_a_failure_in_every_attempt() {
    for sequence in [
        "setup:passed call:failed teardown:passed setup:passed call:rerun teardown:passed setup:passed call:failed teardown:passed",
        "call:failed setup:passed call:rerun teardown:passed setup:passed call:failed teardown:passed",
    ] {
        let report = retried(sequence);
        assert!(!report.unmatched_failure, "{sequence}");
        assert_eq!(report.completed.len(), 2, "{sequence}");
        assert_eq!(report.completed[1].results[0].outcome, Outcome::Fail);
        assert_eq!(report.completed[1].results[0].errors.len(), 1);
    }
    let report = retried(
        "setup:passed call:failed teardown:passed setup:passed call:rerun teardown:passed setup:passed call:passed teardown:passed",
    );
    assert_eq!(report.completed.len(), 1);
}

#[test]
fn rerun_exhaustion_reports_the_last_failure_or_skip() {
    let retry = "setup:passed call:rerun teardown:passed";
    for (last, message) in [
        ("setup:skipped teardown:passed", ""),
        ("setup:passed call:failed teardown:passed", "phase 7"),
        ("setup:failed teardown:passed", "[setup] phase 6"),
        (
            "setup:passed call:passed teardown:failed",
            "[teardown] phase 8",
        ),
        ("setup:passed call:skipped teardown:passed", ""),
    ] {
        let report = retried(&format!("{retry} {retry} {last}"));
        assert!(!report.unmatched_failure);
        assert_eq!(report.completed.len(), 2, "{last}");
        let result = &report.completed[1].results[0];
        if message.is_empty() {
            assert_eq!(result.outcome, Outcome::Skip);
        } else {
            assert_eq!(result.outcome, Outcome::Fail);
            assert_eq!(result.errors.len(), 1);
            assert_eq!(result.errors[0]["message"], message);
        }
    }
}

#[test]
fn rerun_needs_a_fresh_complete_attempt_with_known_outcomes() {
    for partial in [
        "",
        "teardown:passed",
        "setup:passed",
        "setup:passed call:passed",
        "setup:passed call:failed",
        "setup:passed teardown:passed",
        "call:passed teardown:passed",
        "setup:passed call:rerun teardown:passed",
        "setup:passed call:other teardown:passed",
        "other:passed call:passed teardown:passed",
        "setup:passed other:passed teardown:passed",
        "setup:passed call:passed other:passed",
        "setup:skipped call:passed teardown:passed",
        "setup:passed call:passed teardown:passed setup:passed",
        "setup:passed call:passed teardown:passed call:rerun teardown:passed",
        "setup:other call:rerun teardown:passed setup:passed call:passed teardown:passed",
    ] {
        let report = retried(&format!(
            "setup:passed call:rerun teardown:passed {partial}"
        ));
        assert!(!report.unmatched_failure, "{partial}");
        assert_eq!(report.completed.len(), 1, "{partial}");
        assert_eq!(report.completed[0].path, "a.py");
    }
}

mod xdist;

mod subtests;

#[test]
fn shared_attempts_keep_only_the_final_errors_and_all_the_time() {
    let report = shared_batch(include_str!(
        "../../../../../test/contracts/pytest/attempts.jsonl"
    ));
    assert!(report.unmatched_failure); // e.py: two calls without a setup
    let b = report.completed.iter().find(|f| f.path == "b.py").unwrap();
    assert_eq!(b.results.len(), 4);
    for (test, (name, ms)) in b.results.iter().zip([
        ("exhausted", 6.),
        ("subtests", 6.),
        ("buffered", 9.),
        ("late-failure", 3.),
    ]) {
        assert_eq!(test.full_name, name);
        assert_eq!(test.outcome, Outcome::Fail);
        assert_eq!(test.errors.len(), 1);
        assert_eq!(
            test.errors[0]["message"],
            if name == "late-failure" {
                "no setup"
            } else {
                "last"
            }
        );
        assert_eq!(test.duration_ms, ms);
    }
    assert!(!report.completed.iter().any(|f| f.path == "c.py"));
    assert!(!report.completed.iter().any(|f| f.path == "e.py"));
    assert!(!report.completed.iter().any(|f| f.path == "f.py"));
    let d = report.completed.iter().find(|f| f.path == "d.py").unwrap();
    assert_eq!(d.results[0].outcome, Outcome::Fail);
    assert_eq!(d.results[0].errors[0]["message"], "sub");
    assert_eq!(d.results[0].errors[1]["message"], "own");
}
