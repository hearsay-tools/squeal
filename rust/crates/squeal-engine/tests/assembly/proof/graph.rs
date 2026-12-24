use super::*;
use crate::python_kit::inventory_paths;
use squeal_engine::assembly::kit::{Change, Distance};

#[test]
fn dynamic_import_only_marks_its_own_closure_incomplete() {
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
        e.status()
            .files
            .iter()
            .any(|f| f.file.path == "test_sample.py" && f.current)
    });
    let status = e.status();
    let dynamic = status
        .files
        .iter()
        .find(|f| f.file.path == "test_dynamic.py")
        .unwrap();
    assert!(!dynamic.current);
    for row in e.status_view().file_details() {
        if row.file.path == "test_dynamic.py" {
            assert_eq!(
                row.incomplete,
                Some("test_dynamic.py:4: dynamic import_module")
            );
            assert!(!row.keyed);
        } else {
            assert_eq!(row.incomplete, None);
            assert!(row.keyed && row.file.current);
        }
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
fn syntax_error_only_marks_readers_and_keeps_sibling_edges() {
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
        if row.file.path == "test_loads.py" {
            assert_eq!(row.incomplete, Some("leaf.py:2: does not parse"));
            assert!(!row.keyed);
        } else {
            assert_eq!(row.incomplete, None);
            assert!(row.keyed);
        }
    }
    e.shutdown().unwrap();
}

fn assert_incomplete(e: &WorktreeEngine, reason: &str) {
    let view = e.status_view();
    let row = view.file_details().next().unwrap();
    assert_eq!(row.incomplete, Some(reason));
    assert!(!row.keyed && !row.file.current);
}

fn assert_pass(e: &mut WorktreeEngine) {
    let batch = result(e, 0);
    assert_eq!(batch.files[0].decision, Decision::Accepted, "{batch:?}");
    assert_eq!(batch.files[0].states[0].outcome, Outcome::Pass);
    let view = e.status_view();
    let row = view.file_details().next().unwrap();
    assert_eq!(row.incomplete, None);
    assert!(row.keyed && row.file.current);
}

#[test]
fn k3_syntax_break_runs_and_recovers() {
    let t = Scratch::new("k3");
    python(&t);
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_loads.py"]}],"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write(
        "test_loads.py",
        "from leaf import value\ndef test_loads(): assert value == 1\n",
    );
    t.write("leaf.py", "value = 1\n");
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    e.enable_kit();
    assert_pass(&mut e);
    t.write("leaf.py", "value = (\n");
    e.reconcile();
    assert!(
        inventory_paths(&mut e, "test_loads.py")
            .file
            .iter()
            .any(|p| p == "leaf.py")
    );
    assert_incomplete(&e, "leaf.py:1: does not parse");
    let broken = result(&mut e, 0);
    assert_eq!(broken.end, End::Completed, "{broken:?}");
    assert_eq!(broken.files[0].decision, Decision::Stale);
    assert!(broken.files[0].states.is_empty());
    assert_incomplete(&e, "leaf.py:1: does not parse");
    let run = e.take_kit_run().unwrap();
    let file = run.file(&broken.files[0].file).unwrap();
    assert!(file.completed && file.file_error && file.results.is_empty());
    let stack = run.raw.as_ref().unwrap()["fileErrors"][0]["errors"][0]["stack"]
        .as_str()
        .unwrap();
    assert!(
        stack.contains("SyntaxError") && stack.contains("leaf.py"),
        "{stack}"
    );
    t.write("leaf.py", "value = 1  # repaired\n");
    e.reconcile();
    assert_pass(&mut e);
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
    assert_pass(&mut e);
    e.shutdown().unwrap();
}

#[test]
fn k4_and_k10_dynamic_import_survives_restart_without_certifying_the_graph() {
    dynamic("test_sample.py");
}

#[test]
fn k5_dynamic_import_in_plugin_and_conftest() {
    dynamic("setup_hook.py");
    dynamic("conftest.py");
}

fn dynamic(source: &str) {
    let t = Scratch::new("computed");
    python(&t);
    t.write("hidden.py", "value = 1\n");
    let args: &[&str] = if source == "setup_hook.py" {
        &["-p", "setup_hook"]
    } else {
        &[]
    };
    if source == "test_sample.py" {
        t.write(source, "import importlib\ndef test_sample():\n    name = 'hidden'\n    assert importlib.import_module(name).value == 1\n");
    } else {
        let project =
            object! {"name"=>"py", "include"=>array!["test_sample.py"], "args"=>args.to_vec()};
        let config = object! {"pytest"=>array![project], "baseline"=>object!{"onStart"=>"lookup-then-run-missing"}};
        t.write("squeal.config.json", &squeal_json::to_string(&config));
        t.write(source, "import builtins\nimport importlib\nname = 'hidden'\nbuiltins.answer = importlib.import_module(name).value\n");
        t.write("test_sample.py", "def test_sample(): assert answer == 1\n");
    }
    let reason = format!("{source}:4: dynamic import_module");
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    e.enable_kit();
    let walk = inventory_paths(&mut e, "test_sample.py");
    assert!(
        !walk
            .file
            .iter()
            .chain(&walk.project)
            .any(|p| p == "hidden.py")
    );
    assert_incomplete(&e, &reason);
    let observed = python_kit::learned(&mut e, false);
    assert_incomplete(&e, &reason);
    python_kit::assert_raw(&mut e, source, "pass");
    let key = e.status().files[0].key.clone();
    e.shutdown().unwrap();
    let mut e = python_kit::restart(&t, observed);
    let walk = inventory_paths(&mut e, "test_sample.py");
    let paths = if source == "setup_hook.py" {
        walk.project
    } else {
        walk.file
    };
    assert!(
        paths.iter().any(|p| p == "hidden.py"),
        "{source}: {paths:?}"
    );
    assert_incomplete(&e, &reason);
    assert_eq!(key, e.status().files[0].key);
    t.write("hidden.py", "value = 2\n");
    e.reconcile();
    let batch = result(&mut e, 0);
    assert_ne!(batch.files[0].key, key);
    assert_eq!(batch.files[0].decision, Decision::Stale);
    assert_incomplete(&e, &reason);
    python_kit::assert_raw(&mut e, source, "fail");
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
