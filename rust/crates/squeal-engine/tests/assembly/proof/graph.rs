use super::*;
use crate::python_kit::inventory_paths;
use squeal_engine::assembly::kit::{Change, Distance};

#[test]
fn dynamic_import_only_notes_its_own_closure() {
    let t = Scratch::new("dynamic");
    python(&t);
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_*.py"],"batchSize":1}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write("test_dynamic.py", "import importlib\ndef test_sample():\n    name = 'os'\n    importlib.import_module(name)\n");
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    inventory(&mut e, |_| {});
    assert_eq!(e.status().files.len(), 2);
    until(|| {
        pump(&mut e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        e.status().files.iter().all(|f| f.current)
    });
    for row in e.status_view().file_details() {
        let note = "test_dynamic.py:4: dynamic import_module";
        let dynamic = row.file.path == "test_dynamic.py";
        assert_eq!(row.learned, dynamic.then_some(note));
        assert_eq!(row.saving, Saving::Yes);
        assert!(row.keyed && row.file.current);
    }
    e.shutdown().unwrap();
}

#[test]
fn graph_includes_later_slot_plugin_and_import_candidates() {
    let t = Scratch::new("slot-plugins");
    python(&t);
    t.write("squeal.config.json", r#"{"pytest":[{"name":"py","include":["test_sample.py"],"env":{"PYTHONPATH":"src{slot}","PYTEST_PLUGINS":"plugin{slot0}"},"slots":{"max":3}}]}"#);
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        let Some((token, write)) = e.pending() else {
            return false;
        };
        if matches!(write, Write::Inventory(_)) {
            let inputs = e.inventory_inputs().unwrap();
            for path in ["src2/shutil.py", "src3/plugin2.py"] {
                assert!(
                    inputs.names.iter().any(|p| p == path.as_bytes()),
                    "{path}: {inputs:?}"
                );
            }
            return true;
        }
        e.ack(token).unwrap();
        false
    });
    e.shutdown().unwrap();
}

#[test]
fn syntax_error_only_notes_readers_and_keeps_sibling_edges() {
    let t = Scratch::new("syntax");
    python(&t);
    t.write(
        "squeal.config.json",
        r#"{"pytest":[{"name":"py","include":["test_*.py"]}]}"#,
    );
    t.write("test_loads.py", "import other, leaf\n");
    t.write("leaf.py", "# broken\nvalue = (\n");
    t.write("other.py", "import nested\n");
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let paths = inventory_paths(&mut e, "test_loads.py").file;
    for input in ["leaf.py", "other.py", "nested.py"] {
        assert!(paths.iter().any(|p| p == input), "{paths:?}");
    }
    assert_eq!(e.status().files.len(), 2);
    for row in e.status_view().file_details() {
        let loads = row.file.path == "test_loads.py";
        assert_eq!(row.learned, loads.then_some("leaf.py:2: does not parse"));
        assert_eq!(row.saving, Saving::Yes);
        assert!(row.keyed);
    }
    e.shutdown().unwrap();
}

/// The source does not name every import. That is a note, and bars nothing.
pub(super) fn assert_note(e: &WorktreeEngine, note: Option<&str>) {
    let view = e.status_view();
    let row = view.file_details().next().unwrap();
    assert_eq!((row.learned, row.saving), (note, Saving::Yes));
}

/// The next result is stored, and is of the files as they are now.
pub(super) fn assert_stored(e: &mut WorktreeEngine, outcome: Outcome) -> ResultBatch {
    let batch = result(e, 0);
    assert_eq!(batch.end, End::Completed, "{batch:?}");
    assert_eq!(batch.files[0].decision, Decision::Accepted, "{batch:?}");
    let mut states = batch.files[0].states.iter();
    let failed = states.any(|s| s.outcome == Outcome::Fail);
    assert_eq!(failed, outcome == Outcome::Fail, "{batch:?}");
    let row = &e.status().files[0];
    assert!(row.current && row.key == batch.files[0].key, "{row:?}");
    batch
}

const LOADS: &str = "from leaf import value\ndef test_loads(): assert value == 1\n";

fn loads(name: &str) -> Scratch {
    let t = Scratch::new(name);
    python(&t);
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_loads.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write("test_loads.py", LOADS);
    t.write("leaf.py", "from far import value\n");
    t.write("far.py", "value = 1\n");
    t
}

#[test]
fn k3_syntax_break_runs_and_recovers() {
    let files = [
        ("test_loads.py", LOADS),
        ("leaf.py", "from far import value\n"),
        ("far.py", "value = 1\n"),
    ];
    let t = loads("k3");
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    e.enable_kit();
    assert_stored(&mut e, Outcome::Pass);
    for (path, good) in files {
        t.write(path, &format!("{good}broken = (\n"));
        e.reconcile();
        let walk = inventory_paths(&mut e, "test_loads.py").file;
        assert!(walk.iter().any(|p| p == path), "{path}: {walk:?}");
        let line = good.lines().count() + 1;
        let note = format!("{path}:{line}: does not parse");
        assert_note(&e, Some(&note));
        let broken = assert_stored(&mut e, Outcome::Fail);
        let run = e.take_kit_run().unwrap();
        let file = run.file(&broken.files[0].file).unwrap();
        assert!(file.completed && file.file_error && file.results.is_empty());
        let stack = run.raw.as_ref().unwrap()["fileErrors"][0]["errors"][0]["stack"]
            .as_str()
            .unwrap();
        assert!(
            stack.contains("SyntaxError") && stack.contains(path),
            "{stack}"
        );
        t.write(path, &format!("{good}# repaired\n"));
        e.reconcile();
        assert_stored(&mut e, Outcome::Pass);
        assert_note(&e, None);
    }
    e.shutdown().unwrap();
}

/// Pytest ends before it takes any test file, so there is no result to keep.
/// The stable has none here either (0.1.812).
#[test]
fn a_conftest_that_does_not_parse_leaves_no_result_and_recovers() {
    let t = loads("broken-conftest");
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let pass = assert_stored(&mut e, Outcome::Pass);
    t.write("conftest.py", "value = (\n");
    e.reconcile();
    let broken = result(&mut e, 0);
    assert_eq!(broken.end, End::Crashed, "{broken:?}");
    assert_ne!(broken.files[0].key, pass.files[0].key);
    assert_eq!(broken.files[0].decision, Decision::Unknown);
    let mut states = broken.files[0].states.iter();
    assert!(states.all(|s| s.outcome == Outcome::Unknown), "{broken:?}");
    assert!(format!("{:?}", broken.failure).contains("SyntaxError"));
    assert!(!e.status().files[0].current);
    t.write("conftest.py", "value = 1\n");
    e.reconcile();
    assert_stored(&mut e, Outcome::Pass);
    e.shutdown().unwrap();
}

#[test]
fn a_syntax_error_from_before_the_first_start_fails_at_once() {
    let t = loads("born-broken");
    t.write("far.py", "value = (\n");
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    assert_stored(&mut e, Outcome::Fail);
    assert_note(&e, Some("far.py:1: does not parse"));
    t.write("far.py", "value = 1\n");
    e.reconcile();
    assert_stored(&mut e, Outcome::Pass);
    e.shutdown().unwrap();
}

#[test]
fn k9_missing_candidate_recovers_on_creation() {
    use squeal_engine::outcomes::Check;
    let t = Scratch::new("k9");
    python(&t);
    t.write(
        "test_sample.py",
        "import later\ndef test_sample(): assert later.value == 1\n",
    );
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    assert!(
        inventory_paths(&mut e, "test_sample.py")
            .file
            .iter()
            .any(|p| p == "later.py")
    );
    let missing = result(&mut e, 0);
    assert_eq!(missing.files[0].decision, Decision::Accepted, "{missing:?}");
    assert_eq!(missing.files[0].states[0].check, Check::File);
    assert_eq!(missing.files[0].states[0].outcome, Outcome::Fail);
    t.write("later.py", "value = 1\n");
    e.reconcile();
    assert_stored(&mut e, Outcome::Pass);
    assert_note(&e, None);
    e.shutdown().unwrap();
}

#[test]
fn k10_child_import_is_direct_and_rekeys_after_restart() {
    let t = Scratch::new("child");
    python(&t);
    t.write("dep.py", "value = 1\n");
    t.write("test_sample.py", r#"import subprocess, sys
def test_sample():
    assert subprocess.check_output([sys.executable, '-c', 'import dep;print(dep.value)']).strip() == b'1'
"#);
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    e.enable_kit();
    assert!(
        !inventory_paths(&mut e, "test_sample.py")
            .file
            .iter()
            .any(|p| p == "dep.py")
    );
    let observed = python_kit::learned(&mut e, true);
    let run = e.take_kit_run().unwrap();
    assert_eq!(run.learned.as_ref(), Some(&observed));
    let file = &run.committed.files[0].file;
    assert_eq!(file.path, "test_sample.py");
    assert!(run.file(file).unwrap().direct.contains(&"dep.py"));
    assert!(e.status().files[0].current);
    let key = e.status().files[0].key.clone();
    e.shutdown().unwrap();
    let mut e = python_kit::restart(&t, observed);
    assert!(
        inventory_paths(&mut e, "test_sample.py")
            .file
            .iter()
            .any(|p| p == "dep.py")
    );
    assert_eq!(key, e.status().files[0].key);
    t.write("dep.py", "value = 2\n");
    e.kit_edit("dep.py", Change::Change).unwrap();
    let failed = result(&mut e, 0);
    let edit = e.kit().edit.as_ref().unwrap();
    assert_eq!(edit.affected(file), Distance::None);
    assert_ne!(failed.files[0].key, key);
    assert_eq!(failed.files[0].states[0].outcome, Outcome::Fail);
    e.shutdown().unwrap();
}
