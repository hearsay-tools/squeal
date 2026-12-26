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
    let events = r#"{"type":"start"}
{"type":"start"}
{"type":"collected","items":[{"nodeid":"a.py::a","path":"/repo/a.py"}]}
{"type":"phase","nodeid":"a.py::a","when":"setup","outcome":"passed"}
{"type":"phase","nodeid":"a.py::a","when":"setup","outcome":"passed"}
{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"passed"}
{"type":"phase","nodeid":"a.py::a","when":"call","outcome":"passed"}
{"type":"phase","nodeid":"a.py::a","when":"teardown","outcome":"passed"}
{"type":"phase","nodeid":"a.py::a","when":"teardown","outcome":"passed"}
{"type":"session","exitstatus":0}
{"type":"session","exitstatus":0}"#;
    assert!(container(0, &["a.py"], events).failure.is_none());
    assert!(container(2, &["a.py"], events).failure.is_some());
}

#[test]
fn unfinished_file_does_not_discharge_its_directory_failure() {
    let report = batch(
        &["a.py".into(), "tests/b.py".into()],
        r#"{"type":"collect","path":"/repo/tests","nodeid":"tests","outcome":"failed"}
{"type":"collected","items":[{"nodeid":"a.py::a","path":"/repo/a.py"},{"nodeid":"tests/b.py::b","path":"/repo/tests/b.py"}]}
{"type":"phase","nodeid":"a.py::a","when":"teardown","outcome":"passed"}"#,
    );
    assert!(report.unmatched_failure);
    assert_eq!(report.completed.len(), 1);
    assert_eq!(report.completed[0].path, "a.py");
}
