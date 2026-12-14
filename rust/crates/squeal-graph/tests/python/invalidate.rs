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

#[test]
fn new_shadow_fast_path_or_init_rekeys_only_candidate_holders() {
    let unit = "tests/unit/test_core.py";
    for (path, expected) in [
        (
            "app.py",
            vec![
                "outcomes/test_collection_error.py",
                "outcomes/test_pass.py",
                "tests/test_entry_plugin.py",
                "tests/test_resources.py",
                unit,
            ],
        ),
        ("src/app/fast_impl.py", vec![unit]),
        ("packages/other/src/acme/__init__.py", vec![unit]),
    ] {
        let (tmp, files) = small();
        let mut opts = PytestGraphOptions::new(tmp.path(), &[]);
        opts.test_files = files.clone();
        let mut graph = PytestGraph::new(opts).unwrap();
        let before: Vec<_> = files
            .iter()
            .map(|file| graph.closure(file).unwrap())
            .collect();
        for c in &before {
            assert_eq!(
                c.paths.iter().any(|p| p == path),
                expected.contains(&c.test_file.as_str()),
                "{}: {path}",
                c.test_file
            );
        }
        write(tmp.path(), path, "X = 1");
        graph.invalidate(&[InvalidatedPath { path, kind: Add }]);
        for c in before {
            let new = graph.closure(&c.test_file).unwrap();
            if expected.contains(&c.test_file.as_str()) {
                assert!(new.paths.iter().any(|p| p == path));
            } else {
                assert_eq!(new, c);
            }
        }
        let affected = graph.affected(&[path]);
        let mut all = affected.direct;
        all.extend(affected.transitive);
        all.sort();
        assert_eq!(all, expected);
    }
}

#[test]
fn structural_changes_refresh_roots_without_reparsing_unchanged_files() {
    use squeal_graph::python::SearchSource;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let test = "test_x.py";
    let pth = "env/lib/python3.13/site-packages/pkg.pth";
    let cfg = "env/pyvenv.cfg";
    let setup = "setup.cfg";
    let config = "config/custom.ini";
    let mut opts = PytestGraphOptions::new(root, &[test]);
    opts.env = Some("env".into());
    opts.config_file = Some(config.into());
    write(root, test, "import pkg\nimport distutils");
    for dir in ["src", "lib"] {
        write(root, &format!("{dir}/pkg.py"), "");
    }
    write(root, "src/distutils.py", "");
    write(root, setup, "[metadata]\nname=pkg");
    let mut graph = PytestGraph::new(opts).unwrap();
    let has = |graph: &mut PytestGraph, path: &str| {
        graph.closure(test).unwrap().paths.iter().any(|p| p == path)
    };
    assert!(has(&mut graph, "src/pkg.py"));
    assert!(!has(&mut graph, "src/distutils.py"));
    write(root, ".python-version", "3.13");
    graph.invalidate(&[InvalidatedPath {
        path: ".python-version",
        kind: Change,
    }]);
    assert!(has(&mut graph, "src/distutils.py"));
    write(
        root,
        setup,
        "[metadata]\nname=pkg\n[options]\npackage_dir=\n    = lib",
    );
    graph.invalidate(&[InvalidatedPath {
        path: setup,
        kind: Change,
    }]);
    assert!(has(&mut graph, "lib/pkg.py"));
    write(
        root,
        "pyproject.toml",
        "[project]\nname='pkg'\n[build-system]\nbuild-backend='uv_build'",
    );
    graph.invalidate(&[InvalidatedPath {
        path: "pyproject.toml",
        kind: Change,
    }]);
    assert!(has(&mut graph, "src/pkg.py"));
    // Leave one edit unreported: the cached parse must survive unrelated changes.
    write(root, test, "import next");
    write(root, cfg, "version = 3.13");
    write(root, pth, "../../../../lib");
    graph.invalidate(&[InvalidatedPath {
        path: cfg,
        kind: Add,
    }]);
    assert_eq!(graph.search_path().source, SearchSource::Environment);
    assert!(has(&mut graph, "lib/pkg.py"));
    write(root, pth, "../../../../src");
    graph.invalidate(&[InvalidatedPath {
        path: pth,
        kind: Change,
    }]);
    assert!(has(&mut graph, "src/pkg.py"));
    write(root, pth, "../../../../lib");
    graph.invalidate(&[InvalidatedPath {
        path: config,
        kind: Change,
    }]);
    assert!(has(&mut graph, "lib/pkg.py"));
    graph.invalidate(&[
        InvalidatedPath {
            path: test,
            kind: Change,
        },
        InvalidatedPath {
            path: "new.py",
            kind: Add,
        },
    ]);
    assert!(has(&mut graph, "next.py"));
    assert!(!has(&mut graph, "lib/pkg.py"));
}

#[test]
fn reparse_only_changed_file_and_propagate_changed_reasons() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "test.py", "import dep");
    write(root, "dep.py", "import_module(name)");
    let mut graph = PytestGraph::new(PytestGraphOptions::new(root, &["test.py"])).unwrap();
    assert_eq!(
        graph.closure("test.py").unwrap().incomplete,
        ["dep.py:1: computed import"]
    );
    write(root, "test.py", "");
    write(root, "dep.py", "\nimport_module(name)");
    graph.invalidate(&[InvalidatedPath {
        path: "dep.py",
        kind: Change,
    }]);
    assert_eq!(
        graph.closure("test.py").unwrap().incomplete,
        ["dep.py:2: computed import"]
    );
    graph.invalidate(&[InvalidatedPath {
        path: "test.py",
        kind: Change,
    }]);
    assert_eq!(graph.closure("test.py").unwrap().paths, ["test.py"]);
    assert!(graph.incomplete_closures().is_empty());
}

#[test]
fn latin1_comment_preserves_transitive_imports_across_reparse() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let path = "unicode_dep.py";
    write(root, "test.py", "import unicode_dep");
    write(root, "foo.py", "");
    write(root, "bar.py", "");
    std::fs::write(
        root.join(path),
        b"# coding: latin-1\n# caf\xe9\nimport foo\n",
    )
    .unwrap();
    let cold = || PytestGraph::new(PytestGraphOptions::new(root, &["test.py"])).unwrap();
    let mut graph = cold();
    let check = |graph: &mut PytestGraph, imported: &str, other: &str| {
        let closure = graph.closure("test.py").unwrap();
        assert_eq!(closure.paths, [imported, "test.py", path]);
        assert!(closure.complete && closure.incomplete.is_empty());
        let plugin = graph.plugin_closure(&["unicode_dep"]);
        assert_eq!(plugin.paths, [imported, path]);
        assert!(plugin.complete && plugin.incomplete.is_empty());
        let affected = graph.affected(&[imported]);
        assert!(affected.direct.is_empty());
        assert_eq!(affected.transitive, ["test.py"]);
        let stale = graph.affected(&[other]);
        assert!(stale.direct.is_empty() && stale.transitive.is_empty());
    };
    check(&mut graph, "foo.py", "bar.py");
    std::fs::write(
        root.join(path),
        b"# coding: latin-1\n# caf\xe9\nimport bar\n",
    )
    .unwrap();
    graph.invalidate(&[InvalidatedPath { path, kind: Change }]);
    check(&mut graph, "bar.py", "foo.py");
    check(&mut cold(), "bar.py", "foo.py");
}
