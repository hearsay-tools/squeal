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
