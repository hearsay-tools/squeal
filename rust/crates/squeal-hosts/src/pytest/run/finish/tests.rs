use super::*;
use crate::{process::group::ProcessExit, pytest::run::read_batch};

fn batch(files: &[String], events: &str) -> BatchReport {
    let root = Path::new("/repo");
    read_batch(root, root, root, root, files, &Default::default(), events)
}

fn container(code: i32, files: &[&str], events: &str) -> RunReport {
    let files = files.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let exit = UnitExit {
        exit: ProcessExit {
            code: Some(code),
            ..Default::default()
        },
        signalled: false,
    };
    let mut run = RunReport::new("py");
    run.merge(
        batch(&files, events),
        &exit,
        files,
        Path::new("/repo/stderr"),
        Source::Container,
    )
    .unwrap();
    run
}

#[test]
fn two_complete_reporters_cannot_certify_exit_two() {
    let events = r#"{"type":"start","pid":1}
{"type":"start","pid":2}
{"type":"collected","items":[{"nodeid":"a.py::a","path":"/repo/a.py"}]}
{"type":"phase","pid":1,"nodeid":"a.py::a","when":"setup","outcome":"passed"}
{"type":"phase","pid":2,"nodeid":"a.py::a","when":"setup","outcome":"passed"}
{"type":"phase","pid":1,"nodeid":"a.py::a","when":"call","outcome":"passed"}
{"type":"phase","pid":2,"nodeid":"a.py::a","when":"call","outcome":"passed"}
{"type":"phase","pid":1,"nodeid":"a.py::a","when":"teardown","outcome":"passed"}
{"type":"phase","pid":2,"nodeid":"a.py::a","when":"call","outcome":"passed"}
{"type":"phase","pid":2,"nodeid":"a.py::a","when":"teardown","outcome":"passed"}
{"type":"session","pid":1,"exitstatus":0}
{"type":"session","pid":2,"exitstatus":0}"#;
    assert!(container(0, &["a.py"], events).failure.is_none());
    assert!(container(2, &["a.py"], events).failure.is_some());
}

#[test]
fn unfinished_file_does_not_discharge_its_directory_failure() {
    let report = batch(
        &["a.py".into(), "tests/b.py".into()],
        r#"{"type":"collect","path":"/repo/tests","nodeid":"tests","outcome":"failed"}
{"type":"collected","items":[{"nodeid":"a.py::a","path":"/repo/a.py"},{"nodeid":"tests/b.py::b","path":"/repo/tests/b.py"}]}
{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"passed"}
{"type":"phase","nodeid":"a.py::a","when":"teardown","outcome":"passed"}"#,
    );
    assert!(report.unmatched_failure);
    assert_eq!(report.completed.len(), 1);
    assert_eq!(report.completed[0].path, "a.py");
}

const SKIP: &str = r#"{"type":"collect","path":"/repo/a.py","nodeid":"a.py","kind":"Module","outcome":"skipped","hasItems":false,"longrepr":"no db"}"#;
const END: &str = r#"{"type":"collected","items":[]}
{"type":"session","exitstatus":5}"#;

#[test]
fn exit_five_accepts_a_module_skip_alone_or_beside_an_empty_file() {
    let alone = container(5, &["a.py"], &format!("{SKIP}\n{END}"));
    assert!(alone.failure.is_none(), "{alone:?}");
    assert_eq!(alone.completed[0].skipped.as_ref().unwrap(), "no db");
    let empty = r#"{"type":"collect","path":"/repo/b.py","nodeid":"b.py","outcome":"passed","hasItems":false}"#;
    let mixed = container(5, &["a.py", "b.py"], &format!("{SKIP}\n{empty}\n{END}"));
    assert!(mixed.failure.is_none(), "{mixed:?}");
    assert_eq!(mixed.completed[0].skipped.as_ref().unwrap(), "no db");
    assert!(mixed.completed[1].empty_collection);
}

#[test]
fn exit_five_rejects_partial_or_filtered_skips() {
    for input in [
        format!("{SKIP}\n{{\"type\":\"collected\",\"items\":[]}}"),
        format!("{SKIP}\n{}", END.replace(":5", ":2")),
        format!(
            "{}\n{END}",
            SKIP.replace("a.py\",\"kind", "a.py::Test\",\"kind")
        ),
        format!(
            "{}\n{END}",
            SKIP.replace("\"nodeid\":\"a.py", "\"nodeid\":\"b.py")
        ),
        format!(
            "{}\n{END}",
            SKIP.replace("a.py\",\"kind", "a.py::Test/../a.py\",\"kind")
        ),
        format!("{}\n{END}", SKIP.replace("/repo/a.py", "/repo/b.py")),
        format!("{}\n{END}", SKIP.replace("false", "true")),
        format!("{}\n{END}", SKIP.replace("false", "null")),
        format!("{}\n{END}", SKIP.replace("skipped", "unknown")),
        format!(
            r#"{SKIP}
{{"type":"collected","items":[{{"nodeid":"a.py::a","path":"/repo/a.py"}}]}}
{{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"passed"}}
{{"type":"phase","nodeid":"a.py::a","when":"teardown","outcome":"passed"}}
{{"type":"session","exitstatus":5}}"#
        ),
        format!(
            r#"{SKIP}
{{"type":"deselected","nodeids":["a.py::test_a"]}}
{END}"#
        ),
        format!(
            r#"{SKIP}
{{"type":"deselected","nodeids":["./a.py::test_a"]}}
{END}"#
        ),
        format!(
            r#"{SKIP}
{{"type":"collect","path":"/repo/a.py","nodeid":"a.py::Test","outcome":"passed","hasItems":true}}
{END}"#
        ),
    ] {
        assert!(container(5, &["a.py"], &input).failure.is_some(), "{input}");
    }
    let input = format!("{SKIP}\n{END}");
    assert!(container(5, &["a.py", "b.py"], &input).failure.is_some());
    let filtered = batch(&["a.py".into()], &input.replace("false", "true"));
    assert!(!filtered.completed[0].is_complete());
}

#[test]
fn exit_one_keeps_the_subtest_crash_ahead_of_the_pytest_summary_and_the_neighbour() {
    // pytest 9 reports each subtest, then a failed call for the parent.
    let run = container(
        1,
        &["a.py", "b.py"],
        r#"{"type":"collected","items":[{"nodeid":"a.py::a","path":"/repo/a.py"},{"nodeid":"b.py::b","path":"/repo/b.py"}]}
{"type":"phase","nodeid":"a.py::a","when":"setup","outcome":"passed"}
{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"failed","crash":{"path":"/repo/a.py","line":3,"message":"AssertionError: FIRST"}}
{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"passed"}
{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"skipped"}
{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"failed","longrepr":"contains 1 failed subtest"}
{"type":"phase","nodeid":"a.py::a","when":"teardown","outcome":"passed"}
{"type":"phase","nodeid":"b.py::b","when":"setup","outcome":"passed"}
{"type":"phase","nodeid":"b.py::b","when":"call","outcome":"passed"}
{"type":"phase","nodeid":"b.py::b","when":"teardown","outcome":"passed"}
{"type":"session","exitstatus":1}"#,
    );
    assert!(run.failure.is_none(), "{run:?}");
    assert_eq!(run.completed.len(), 2);
    let test = &run.completed[0].results[0];
    assert_eq!(test.outcome, Outcome::Fail);
    assert_eq!(test.errors[0]["location"]["line"].as_i64(), Some(3));
    assert_eq!(test.errors[1]["message"], "contains 1 failed subtest");
    assert_eq!(
        test.failure.as_ref().unwrap().summary,
        "FIRST (1 more error)"
    );
    assert_eq!(run.completed[1].results[0].outcome, Outcome::Pass);
}

#[test]
fn a_skip_in_an_empty_module_is_a_skip_not_a_pass() {
    let module = r#"{"type":"collect","path":"/repo/a.py","nodeid":"a.py","outcome":"passed","hasItems":false}"#;
    for child in ["a.py::Test", "a.py::Outer::Test"] {
        let skip = format!(
            r#"{{"type":"collect","path":"/repo/a.py","nodeid":"{child}","outcome":"skipped","hasItems":false,"longrepr":"no data"}}"#
        );
        let input = format!("{module}\n{skip}\n{END}");
        let run = container(5, &["a.py"], &input);
        assert!(run.failure.is_none(), "{run:?}");
        assert_eq!(run.completed[0].skipped.as_ref().unwrap(), "no data");
        let sibling = r#"{"type":"collect","path":"/repo/a.py","nodeid":"a.py::Other","outcome":"passed","hasItems":true}"#;
        let deselected = r#"{"type":"deselected","nodeids":["a.py::Other::test_x"]}"#;
        for other in [sibling, deselected] {
            let hidden = format!("{module}\n{skip}\n{other}\n{END}");
            assert!(container(5, &["a.py"], &hidden).failure.is_some());
            assert!(!batch(&["a.py".into()], &hidden).completed[0].is_complete());
        }
        let wrong = input.replace(child, "b.py::Test");
        assert!(container(5, &["a.py"], &wrong).failure.is_some());
    }
}
