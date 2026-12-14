use super::*;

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
