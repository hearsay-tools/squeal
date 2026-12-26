//! 032-737 beside 032-740. The note of a computed import is no reason to lack
//! a result, so a run that dies says why the file has none.
use super::{graph::assert_note, *};

fn unresolved(e: &mut WorktreeEngine) -> Vec<squeal_engine::assembly::Unresolved> {
    let mut left = None;
    until(|| {
        e.step(0, 1_000).unwrap();
        if let Some((token, write)) = e.pending() {
            let results = matches!(write, Write::Results(_));
            if results {
                left = Some(e.pending_unresolved());
            }
            e.ack(token).unwrap();
        }
        left.is_some()
    });
    left.unwrap()
}

#[test]
fn a_file_with_a_computed_import_names_the_end_of_its_run() {
    let t = Scratch::new("unresolved");
    python(&t);
    t.write("hidden.py", "value = 1\n");
    let test = |body: &str| {
        format!(
            "import importlib, os, signal\ndef test_sample():\n    name = 'hidden'\n    importlib.import_module(name)\n    {body}\n"
        )
    };
    t.write(
        "test_sample.py",
        &test("os.kill(os.getpid(), signal.SIGKILL)"),
    );
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let left = unresolved(&mut e);
    assert_note(&e, Some("test_sample.py:4: dynamic import_module"));
    assert_eq!(left.len(), 1);
    let why = left[0].reason.to_string_lossy();
    assert!(
        why.starts_with("pytest: pytest ended without a complete report for test_sample.py"),
        "{why}"
    );
    assert_eq!(left[0].key.as_ref(), Some(&e.status().files[0].key));
    assert!(!left[0].ran && !left[0].timed_out);
    // A result, and nothing to explain.
    t.write("test_sample.py", &test("assert True"));
    e.reconcile();
    assert_eq!(unresolved(&mut e), []);
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}

/// Only `test_a.py` hangs. The other file of that run gets a run of its own,
/// so nothing is said of it. The limit counts the start of pytest too, and a
/// file that reaches it alone rests at its key: it is far above a slow start.
#[test]
fn a_file_that_runs_again_after_a_time_limit_is_not_unknown() {
    let t = Scratch::new("limit");
    python(&t);
    t.write("squeal.config.json", r#"{"pytest":[{"name":"py","include":["test_*.py"]}],"runner":{"timeoutMs":8000},"env":{"allowlist":["PATH"]},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write("shared.py", "import time\nwait = 0\n");
    let test = "import shared\ndef test_it(): shared.time.sleep(shared.wait)\n";
    t.write("test_a.py", test);
    t.write("test_sample.py", "import shared\ndef test_it(): pass\n");
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    until_in(60, || {
        pump(&mut e, 0);
        let status = e.status();
        status.files.len() == 2 && status.files.iter().all(|f| f.current)
    });
    t.write("shared.py", "import time\nwait = 600\n");
    e.reconcile();
    let mut told = vec![];
    let mut limits = 0;
    until_in(60, || {
        if let Some(batch) = pump(&mut e, 0) {
            limits += usize::from(batch.end == End::TimedOut);
            let news = batch.files.iter().filter(|f| !f.transitions.is_empty());
            told.extend(news.map(|f| f.file.path.clone()));
        }
        limits == 2 && e.status().files.iter().any(|f| f.current)
    });
    assert_eq!(told, ["test_a.py"]);
    e.shutdown().unwrap();
}
