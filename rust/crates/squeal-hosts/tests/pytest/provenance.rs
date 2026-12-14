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
