use super::{small, write};
use squeal_graph::python::{ChangeKind::*, InvalidatedPath, PytestGraph, PytestGraphOptions};

#[test]
fn incremental_edit_add_delete_and_listing_refresh() {
    let (tmp, files) = small();
    let root = tmp.path();
    let mut opts = PytestGraphOptions::new(root, &[]);
    opts.test_files = files.clone();
    let mut graph = PytestGraph::new(opts).unwrap();
    let entry = "tests/test_entry_plugin.py";
    let unit = "tests/unit/test_core.py";
    let affected = graph.affected(&["src/app/version.py"]);
    assert!(affected.direct.is_empty());
    assert!(affected.transitive.contains(&entry.to_string()));
    assert_eq!(graph.affected(&["src/app/core.py"]).direct, [unit]);
    assert_eq!(graph.affected(&["tests/unit/conftest.py"]).direct, [unit]);
    assert_eq!(
        graph.affected(&["tests/conftest.py"]).direct,
        files
            .iter()
            .filter(|s| s.starts_with("tests/"))
            .cloned()
            .collect::<Vec<_>>()
    );
    assert_eq!(graph.affected(&[entry]).direct, [entry]);
    let path = "tests/plugins/extra.py";
    write(root, path, "from app import lazy");
    graph.invalidate(&[InvalidatedPath { path, kind: Change }]);
    let before = graph.closure(entry).unwrap();
    assert!(before.paths.contains(&"src/app/lazy.py".into()));
    let path = "app.py";
    write(root, path, "VERSION=1");
    graph.invalidate(&[InvalidatedPath { path, kind: Add }]);
    let after = graph.closure(entry).unwrap();
    assert!(after.paths.contains(&"app.py".into()));
    assert!(!after.paths.contains(&"src/app/version.py".into()));
    std::fs::remove_file(root.join(path)).unwrap();
    graph.invalidate(&[InvalidatedPath { path, kind: Delete }]);
    assert_eq!(graph.closure(entry).unwrap(), before);
    graph.set_test_files(&[unit]).unwrap();
    assert!(graph.closure(entry).is_err());
    assert_eq!(
        graph
            .affected(&["tests/conftest.py", "src/app/version.py"])
            .direct,
        [unit]
    );
    assert!(
        graph
            .affected(&["tests/conftest.py", "src/app/version.py"])
            .transitive
            .is_empty()
    );
}
