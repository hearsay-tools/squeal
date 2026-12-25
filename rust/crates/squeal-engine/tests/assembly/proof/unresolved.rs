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
    assert_eq!(left[0].key, e.status().files[0].key);
    assert!(!left[0].ran && !left[0].timed_out);
    // A result, and nothing to explain.
    t.write("test_sample.py", &test("assert True"));
    e.reconcile();
    assert_eq!(unresolved(&mut e), []);
    assert!(e.status().files[0].current);
    e.shutdown().unwrap();
}
