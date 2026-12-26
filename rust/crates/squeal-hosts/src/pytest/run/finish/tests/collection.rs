use super::container;
use crate::pytest::run::Outcome;

// xdist 3.8 under -n2: both workers collect, not the controller. Only
// one worker executes the neighbour and its phases are mirrored.
const ERROR: &str = r#"{"type":"collect","pid":2,"nodeid":"b.py","kind":"Module","path":"/repo/b.py","outcome":"failed","longrepr":"E   ImportError: missing"}"#;
const TEST: &str = r#"{"nodeid":"a.py::a","path":"/repo/a.py"}"#;
const PHASES: &str = r#"{"type":"phase","pid":2,"nodeid":"a.py::a","when":"setup","outcome":"passed"}
{"type":"phase","pid":2,"nodeid":"a.py::a","when":"call","outcome":"passed"}
{"type":"phase","pid":2,"nodeid":"a.py::a","when":"teardown","outcome":"passed"}"#;

fn reports(failure: &str, other: &str, neighbour: bool) -> String {
    let item = if neighbour { TEST } else { "" };
    let phases = if neighbour { PHASES } else { "" };
    let main = phases.replace("\"pid\":2", "\"pid\":1");
    format!(
        r#"{{"type":"start","pid":1}}
{{"type":"start","pid":2}}
{failure}
{{"type":"collected","items":[{item}]}}
{{"type":"start","pid":3}}
{other}
{{"type":"collected","items":[{item}]}}
{phases}
{main}
{{"type":"session","pid":2,"exitstatus":1}}
{{"type":"session","pid":3,"exitstatus":1}}
{{"type":"session","pid":1,"exitstatus":1}}"#
    )
}

fn third() -> String {
    ERROR.replace("\"pid\":2", "\"pid\":3")
}

#[test]
fn one_collection_failure_per_file_whether_alone_or_with_a_neighbour() {
    for files in [&["b.py"][..], &["b.py", "a.py"]] {
        let events = reports(ERROR, &third(), files.len() == 2);
        let run = container(1, files, &events);
        assert!(run.failure.is_none(), "{run:?}");
        assert_eq!(run.completed.len(), files.len());
        let error = run.completed[0].file_error.as_ref().unwrap();
        assert_eq!(error.errors.len(), 1);
        assert_eq!(error.described.summary, "missing");
        if files.len() == 2 {
            assert_eq!(run.completed[1].results[0].outcome, Outcome::Pass);
        }
        for exit in [0, 2, 5] {
            assert!(container(exit, files, &events).failure.is_some());
        }
    }
}

#[test]
fn disagreeing_collection_copies_keep_the_reason() {
    let events = reports(ERROR, &third().replace("missing", "different"), false);
    let run = container(1, &["b.py"], &events);
    assert!(run.failure.is_some(), "{run:?}");
    let reason = run.failure.unwrap();
    assert!(reason.contains("missing"), "{reason}");
}

#[test]
fn collection_copies_need_all_and_only_the_workers_in_their_lifetimes() {
    let input = reports(ERROR, &third(), true);
    let start = r#"{"type":"start","pid":3}"#;
    let end = r#"{"type":"session","pid":3,"exitstatus":1}"#;
    for events in [
        reports(ERROR, "", true),
        reports(ERROR, ERROR, true),
        reports(ERROR, &third().replace("missing", "different"), true),
        reports(ERROR, &third().replace("b.py", "c.py"), true),
        reports(ERROR, &third().replace("\"pid\":3,", ""), true),
        reports(ERROR, &third().replace("\"pid\":3", "\"pid\":4"), true),
        reports(ERROR, &format!("{}\n{}", third(), third()), true),
        reports(
            &format!("{ERROR}\n{ERROR}"),
            &format!("{}\n{}", third(), third()),
            true,
        ),
        reports(
            ERROR,
            &format!("{}\n{}", third(), third().replace("\"pid\":3", "\"pid\":1")),
            true,
        ),
        input
            .replace(start, "")
            .replace(end, &format!("{start}\n{end}")),
        input
            .replace(end, "")
            .replace(start, &format!("{start}\n{end}")),
        input.replace(end, ""),
        input.replace(PHASES, ""),
        input.replace("\"teardown\"", "\"call\""),
    ] {
        assert!(
            container(1, &["b.py", "a.py"], &events).failure.is_some(),
            "{events}"
        );
    }
}

#[test]
fn a_shared_directory_error_keeps_its_reason_without_certifying_a_pass() {
    let events = reports(ERROR, &third(), false)
        .replace("b.py", "tests")
        .replace("missing", "broken conftest");
    let run = container(1, &["tests/a.py", "tests/b.py"], &events);
    assert!(run.completed.is_empty());
    let reason = run.failure.unwrap();
    assert!(reason.contains("broken conftest"), "{reason}");

    // Even a full set of file results (one failure and one pass) cannot
    // account for an additional failure shared by both files.
    let directory = ERROR
        .replace("/repo/b.py", "/repo")
        .replace("b.py", ".")
        .replace("missing", "broken conftest");
    let first = format!("{ERROR}\n{directory}");
    let other = first.replace("\"pid\":2", "\"pid\":3");
    let events = reports(&first, &other, true);
    let run = container(1, &["a.py", "b.py"], &events);
    let reason = run.failure.unwrap();
    assert!(reason.contains("broken conftest"), "{reason}");
}

#[test]
fn a_foreign_collector_without_a_start_is_not_the_controller() {
    let input = format!(
        r#"{{"type":"start","pid":1}}
{ERROR}
{{"type":"collected","items":[]}}
{{"type":"session","pid":1,"exitstatus":1}}"#
    );
    assert!(container(1, &["b.py"], &input).failure.is_some());
}

fn failed_collection(path: &str, nodeid: &str, message: &str) -> String {
    format!(
        r#"{{"type":"collect","path":"/repo/{path}","nodeid":"{nodeid}","outcome":"failed","longrepr":"E   {message}"}}"#
    )
}

fn failed_collections(files: &[(&str, &str, &str)]) -> String {
    let mut events = files
        .iter()
        .map(|(path, nodeid, message)| failed_collection(path, nodeid, message))
        .collect::<Vec<_>>();
    events.push(r#"{"type":"collected","items":[]}"#.into());
    events.push(r#"{"type":"session","exitstatus":1}"#.into());
    events.join("\n")
}

#[test]
fn two_broken_collectors_in_one_file_keep_both_errors() {
    for (first, second) in [("ClassOne", "ClassTwo"), ("test_one", "test_two")] {
        let events = failed_collections(&[
            ("b.py", &format!("b.py::{first}"), "first error"),
            ("b.py", &format!("b.py::{second}"), "second error"),
        ]);
        let run = container(1, &["b.py"], &events);
        assert!(run.failure.is_none(), "{run:?}");
        assert_eq!(run.completed.len(), 1, "{run:?}");
        let error = run.completed[0].file_error.as_ref().unwrap();
        assert_eq!(error.errors.len(), 2, "{error:?}");
        assert!(
            error
                .described
                .summary
                .to_string_lossy()
                .contains("first error"),
            "{error:?}"
        );
    }
}

#[test]
fn broken_class_and_module_error_in_different_files_keep_both_files() {
    let events = failed_collections(&[
        ("a.py", "a.py::BrokenClass", "class error"),
        ("b.py", "b.py", "module error"),
    ]);
    let run = container(1, &["a.py", "b.py"], &events);
    assert!(run.failure.is_none(), "{run:?}");
    assert_eq!(run.completed.len(), 2, "{run:?}");
    for (file, message) in [("a.py", "class error"), ("b.py", "module error")] {
        let report = run.completed.iter().find(|f| f.path == file).unwrap();
        let error = report.file_error.as_ref().unwrap();
        assert_eq!(error.errors.len(), 1, "{file}: {error:?}");
        assert!(
            error.described.summary.to_string_lossy().contains(message),
            "{file}: {error:?}"
        );
    }
}
