use super::{live::harness, tree, write};
use squeal_hosts::pytest::{
    Project,
    environment::read_environment,
    run::{Outcome, RunOptions, run_pytest},
};
use std::fs;

#[test]
fn failure_belongs_to_the_target_at_collection() {
    let (_dir, w) = tree();
    let r = w.root();
    harness(r);
    write(r, "other.py", "pass");
    write(
        r,
        "test.py",
        "import os\nos.unlink('test.py')\nos.symlink('other.py','test.py')\nassert False, 'original'",
    );
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let run = run_pytest(&env, &["test.py".into()], &Default::default()).unwrap();
    assert_eq!(run.batches[0].exit.code, Some(1));
    assert_eq!(run.completed[0].results.len(), 1, "{run:?}");
    assert_eq!(run.completed[0].results[0].outcome, Outcome::Fail);
}

#[test]
fn rotation_at_pool_exit_cannot_replace_the_failure() {
    let (_dir, w) = tree();
    harness(w.root());
    write(w.root(), "test.py", "assert False, 'original'");
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let mut opts = RunOptions::default();
    opts.pool.ended = Some(&|batch, exit, _| {
        assert_eq!(exit.code, Some(1));
        fs::rename(&batch.events, batch.events.with_extension("old")).unwrap();
        fs::write(&batch.events, r#"{"type":"collected","items":[]}"#).unwrap();
    });
    let run = run_pytest(&env, &["test.py".into()], &opts).unwrap();
    assert_eq!(run.completed[0].results.len(), 1, "{run:?}");
    assert_eq!(run.completed[0].results[0].outcome, Outcome::Fail);
}

#[test]
fn rotated_during_test_does_not_prove_empty_completion() {
    let (_dir, w) = tree();
    harness(w.root());
    write(
        w.root(),
        "test.py",
        r#"import os, pathlib
log = pathlib.Path(os.environ['SQUEAL_PYTEST_EVENTS'])
log.rename(log.with_suffix('.old'))
log.write_text('{"type":"collected","items":[]}\n')
assert False, 'original'"#,
    );
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let run = run_pytest(&env, &["test.py".into()], &Default::default()).unwrap();
    assert_eq!(run.batches[0].exit.code, Some(1));
    assert!(
        run.failure.is_some()
            || run
                .completed
                .iter()
                .any(|f| f.results.iter().any(|r| r.outcome == Outcome::Fail)),
        "{run:?}"
    );
}

#[test]
fn failed_exit_without_failure_evidence_cannot_certify_empty_results() {
    let (_dir, w) = tree();
    harness(w.root());
    write(
        w.root(),
        "test.py",
        r#"import os, pathlib
log = pathlib.Path(os.environ['SQUEAL_PYTEST_EVENTS'])
log.write_text('{"type":"collected","items":[]}\n')
assert False, 'original'"#,
    );
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let run = run_pytest(&env, &["test.py".into()], &Default::default()).unwrap();
    assert_eq!(run.batches[0].exit.code, Some(1));
    assert!(run.completed.is_empty() && run.failure.is_some(), "{run:?}");
}

#[test]
fn interrupted_session_cannot_hide_a_failure_after_truncation() {
    let (_dir, w) = tree();
    if !super::real::install(w.root()) {
        eprintln!("skipped: pytest unavailable offline");
        return;
    }
    write(
        w.root(),
        "test_a.py",
        r#"import os, pathlib
def test_a():
    pathlib.Path(os.environ['SQUEAL_PYTEST_EVENTS']).write_text('{"type":"collected","items":[]}\n')
    assert False, 'failed after truncate'
def test_b():
    raise KeyboardInterrupt()
"#,
    );
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let run = run_pytest(&env, &["test_a.py".into()], &Default::default()).unwrap();
    assert_eq!(run.batches[0].exit.code, Some(2));
    assert!(run.completed.is_empty() && run.failure.is_some(), "{run:?}");
}

#[test]
fn another_reported_failure_does_not_cover_a_retargeted_file() {
    retarget("other.py", "def test_a(): assert False");
}

#[test]
fn retargeted_call_does_not_belong_to_another_requested_file() {
    retarget("test_b.py", "def test_a(): assert False");
}

#[test]
fn retargeted_collector_does_not_belong_to_another_requested_file() {
    retarget("test_b.py", "raise RuntimeError('oops')");
}

fn retarget(destination: &str, body: &str) {
    let (_dir, w) = tree();
    let root = w.root();
    if !super::real::install(root) {
        eprintln!("skipped: pytest unavailable offline");
        return;
    }
    write(root, "other.py", "pass");
    write(
        root,
        "test_a.py",
        &format!(
            "import os; os.unlink('test_a.py'); os.symlink('{destination}', 'test_a.py')\n{body}"
        ),
    );
    write(root, "test_b.py", "def test_b(): assert False");
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let files = ["test_a.py".into(), "test_b.py".into()];
    let run = run_pytest(&env, &files, &Default::default()).unwrap();
    assert_eq!(run.batches.len(), 1);
    assert_eq!(run.batches[0].exit.code, Some(1));
    assert!(run.failure.is_some(), "{run:?}");
    assert_eq!(run.completed.len(), 1);
    let b = &run.completed[0];
    assert_eq!(b.path, "test_b.py");
    assert!(b.file_error.is_none());
    assert_eq!(b.results.len(), 1);
    assert_eq!(b.results[0].full_name, "test_b");
    assert_eq!(b.results[0].outcome, Outcome::Fail);
}

#[test]
fn unassigned_collection_error_is_not_an_empty_pass_even_on_exit_zero() {
    let (_dir, w) = tree();
    let root = w.root();
    harness(root);
    write(
        root,
        "test.py",
        r#"import os, pathlib
pathlib.Path(os.environ['SQUEAL_PYTEST_EVENTS']).write_text('''{"type":"collect","path":"/unrequested.py","outcome":"failed"}
{"type":"collected","items":[]}
''')"#,
    );
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let run = run_pytest(&env, &["test.py".into()], &Default::default()).unwrap();
    assert_eq!(run.batches[0].exit.code, Some(0));
    assert!(run.completed.is_empty() && run.failure.is_some(), "{run:?}");
}

#[test]
fn ambiguous_failures_cannot_certify_completion() {
    use squeal_hosts::pytest::run::read_batch;
    use std::path::Path;
    let root = Path::new("/repo");
    for input in [
        r#"{"type":"collected","items":[{"nodeid":"same","path":"/repo/a.py"},{"nodeid":"same","path":"/repo/b.py"}]}
{"type":"phase","nodeid":"same","when":"call","outcome":"failed"}
{"type":"phase","nodeid":"same","when":"teardown","outcome":"passed"}"#,
        r#"{"type":"collected","items":[{"nodeid":"a","path":"/repo/a.py"}]}
{"type":"phase","nodeid":"a","when":"call","outcome":"passed"}
{"type":"phase","nodeid":"a","when":"call","outcome":"failed"}
{"type":"phase","nodeid":"a","when":"teardown","outcome":"passed"}"#,
        r#"{"type":"collect","path":"/repo","outcome":"failed"}
{"type":"collected","items":[]}"#,
    ] {
        let report = read_batch(
            root,
            root,
            root,
            root,
            &["a.py".into(), "b.py".into()],
            &Default::default(),
            input,
        );
        assert!(
            report.unmatched_failure && report.completed.is_empty(),
            "{report:?}"
        );
    }
}

#[test]
fn imported_test_belongs_to_each_collecting_module() {
    shared_import(false);
}

#[test]
fn retarget_preserves_the_importing_modules_failure() {
    shared_import(true);
}

fn shared_import(retarget: bool) {
    let (_dir, w) = tree();
    let root = w.root();
    if !super::real::install(root) {
        eprintln!("skipped: pytest unavailable offline");
        return;
    }
    let prefix = if retarget {
        "import os; os.unlink('test_a.py'); os.symlink('test_b.py', 'test_a.py')\ndef test_a(): assert False\n"
    } else {
        ""
    };
    let shared = "def test_shared(request): assert request.module.__name__ == 'test_a'";
    write(root, "test_a.py", &format!("{prefix}{shared}"));
    write(
        root,
        "test_b.py",
        "from test_a import test_shared\ndef test_b(): pass",
    );
    let p = Project::default();
    let env = read_environment(&w, &p).unwrap();
    let files = ["test_a.py".into(), "test_b.py".into()];
    let run = run_pytest(&env, &files, &Default::default()).unwrap();
    assert_eq!(run.batches.len(), 1);
    assert_eq!(run.batches[0].exit.code, Some(1));
    let b = run.completed.last().unwrap();
    assert_eq!(b.path, "test_b.py");
    assert!(b.file_error.is_none());
    assert_eq!(b.results.len(), 2, "{:?}", b.results);
    assert_eq!(b.results[0].full_name, "test_shared");
    assert_eq!(b.results[0].outcome, Outcome::Fail);
    assert_eq!(b.results[1].full_name, "test_b");
    assert_eq!(b.results[1].outcome, Outcome::Pass);
    assert_eq!(run.failure.is_some(), retarget, "{:?}", run.failure);
    assert_eq!(run.completed.len(), if retarget { 1 } else { 2 });
    if !retarget {
        assert_eq!(b.results[0].location.as_ref().unwrap().path, "test_a.py");
        let a = &run.completed[0];
        assert_eq!(a.path, "test_a.py");
        assert!(a.file_error.is_none());
        assert_eq!(a.results.len(), 1);
        assert_eq!(a.results[0].full_name, "test_shared");
        assert_eq!(a.results[0].outcome, Outcome::Pass);
    }
}

#[test]
fn rejected_item_withholds_its_nodeid_owner_relative_to_pytest_rootdir() {
    use squeal_hosts::pytest::run::read_batch;
    use std::path::Path;
    let root = Path::new("/repo");
    for physical in [r#""/repo/tests/b.py""#, "null"] {
        let input = r#"{"type":"collected","items":[{"nodeid":"a.py::test_ok","path":"/repo/tests/a.py"},{"nodeid":"a.py::test_a","path":PHYSICAL},{"nodeid":"b.py::test_b","path":"/repo/tests/b.py"}]}
{"type":"phase","nodeid":"a.py::test_ok","when":"call","outcome":"passed"}
{"type":"phase","nodeid":"a.py::test_ok","when":"teardown","outcome":"passed"}
{"type":"phase","nodeid":"a.py::test_a","when":"call","outcome":"failed"}
{"type":"phase","nodeid":"a.py::test_a","when":"teardown","outcome":"passed"}
{"type":"phase","nodeid":"b.py::test_b","when":"call","outcome":"passed"}
{"type":"phase","nodeid":"b.py::test_b","when":"teardown","outcome":"passed"}"#.replace("PHYSICAL", physical);
        let report = read_batch(
            root,
            &root.join("tests"),
            root,
            root,
            &["tests/a.py".into(), "tests/b.py".into()],
            &Default::default(),
            &input,
        );
        assert!(report.unmatched_failure, "{report:?}");
        assert_eq!(report.completed.len(), 1);
        assert_eq!(report.completed[0].path, "tests/b.py");
        assert_eq!(report.completed[0].results.len(), 1);
        assert_eq!(report.completed[0].results[0].full_name, "test_b");
    }
}
