use super::{small, write};
use squeal_graph::python::{ImportMode, PytestGraph, PytestGraphOptions, SearchSource};

#[test]
fn synced_and_derived_closures_match_including_all_candidates() {
    let (tmp, files) = small();
    let root = tmp.path().canonicalize().unwrap();
    let mut opts = PytestGraphOptions::new(&root, &[]);
    opts.test_files = files.clone();
    let mut bare = PytestGraph::new(opts.clone()).unwrap();
    opts.env = Some(root.join(".venv"));
    for minor in ["3.10", "3.13"] {
        write(&root, ".venv/pyvenv.cfg", &format!("version = {minor}.4"));
        let site = root.join(format!(".venv/lib/python{minor}/site-packages"));
        write(&site, "_app.pth", "../../../../src");
        write(&site, "__other.pth", "../../../../packages/other/src");
        write(&site, "pytest/__init__.py", "import not_in_worktree");
        let mut synced = PytestGraph::new(opts.clone()).unwrap();
        assert_eq!(synced.search_path().source, SearchSource::Environment);
        assert!(files.len() > 5);
        for file in &files {
            assert_eq!(
                synced.closure(file).unwrap(),
                bare.closure(file).unwrap(),
                "{file}"
            );
        }
    }
    let unit = bare.closure("tests/unit/test_core.py").unwrap();
    assert!(!unit.complete);
    assert_eq!(unit.incomplete, ["src/app/core.py:35: computed import"]);
    assert!(!unit.paths.contains(&"src/app/typing_only.py".into()));
    for file in [
        "tests/conftest.py",
        "tests/unit/conftest.py",
        "tests/__init__.py",
        "tests/unit/__init__.py",
        "tests/plugins/extra.py",
        "src/app/core.py",
        "src/app/helpers.py",
        "src/app/util/base.py",
        "src/app/dyn_literal.py",
        "src/app/dunder_literal.py",
        "src/app/fast_impl.py",
        "src/app/slow_impl.py",
        "packages/other/src/acme/ns/mod.py",
        "packages/other/src/acme/__init__.py",
        "app.py",
    ] {
        assert!(
            unit.paths.iter().any(|p| p == file),
            "{file}: {:?}",
            unit.paths
        );
    }
    let plugin = bare.plugin_closure(&["other.plugin"]);
    assert!(plugin.complete);
    for p in ["other/__init__.py", "other/calc.py", "other/plugin.py"] {
        assert!(plugin.paths.contains(&format!("packages/other/src/{p}")));
    }
    assert!(!plugin.paths.contains(&"tests/conftest.py".into()));
}

#[test]
fn all_batch_origins_independent_of_listing_order() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let a = "tests/a/test_a.py";
    let b = "tests/b/test_b.py";
    for f in [a, b] {
        write(root, f, "import helper");
    }
    let helpers = ["tests/a/helper.py", "tests/b/helper.py"];
    for f in helpers {
        write(root, f, "");
    }
    for files in [[a, b], [b, a]] {
        let mut graph = PytestGraph::new(PytestGraphOptions::new(root, &files)).unwrap();
        for helper in helpers {
            assert_eq!(graph.affected(&[helper]).direct, [a, b]);
        }
    }
}

#[test]
fn stdlib_beats_namespace_but_real_pythonpath_shadow_wins() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "tests/test_x.py",
        "from typing import Any\nimport json",
    );
    write(root, "tests/typing/Any.py", "");
    write(root, "src/json.py", "import shadow");
    write(root, "json.py", "import wrong");
    let mut options = PytestGraphOptions::new(root, &["tests/test_x.py"]);
    options.pythonpath.push("src".into());
    let mut graph = PytestGraph::new(options).unwrap();
    let paths = graph.closure("tests/test_x.py").unwrap().paths;
    for p in [
        "tests/typing.py",
        "tests/typing/__init__.py",
        "src/json.py",
        "shadow.py",
    ] {
        assert!(paths.contains(&p.into()), "{p}");
    }
    for p in ["tests/typing/Any.py", "json.py", "wrong.py"] {
        assert!(!paths.contains(&p.into()), "{p}");
    }
}

#[test]
fn regular_package_beats_earlier_namespace_and_module_and_follows_relative_parents() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "test.py", "from pkg.sub import mod");
    write(root, "lib/pkg/sub/mod.py", "import wrong");
    write(root, "pkg.py", "import wrong");
    write(root, "pkg/__init__.py", "");
    write(root, "pkg/sub/__init__.py", "");
    write(
        root,
        "pkg/sub/mod.py",
        "from .. import helper\nfrom ... import beyond",
    );
    write(root, "pkg/helper.py", "import pkg.sub.mod");
    let mut options = PytestGraphOptions::new(root, &["test.py"]);
    options.pythonpath.push("lib".into());
    let paths = PytestGraph::new(options)
        .unwrap()
        .closure("test.py")
        .unwrap()
        .paths;
    assert_eq!(
        paths,
        [
            "lib/pkg.py",
            "lib/pkg/__init__.py",
            "pkg/__init__.py",
            "pkg/helper.py",
            "pkg/sub/__init__.py",
            "pkg/sub/mod.py",
            "test.py"
        ]
    );
}

#[test]
fn plugin_recursion_is_distinct_from_ordinary_imports_and_stops_on_cycles() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "tests/test_x.py",
        "import normal\npytest_plugins = 'plugin'",
    );
    write(root, "normal.py", "pytest_plugins = 'ignored'");
    write(root, "ignored.py", "");
    write(root, "plugin.py", "pytest_plugins = ('next_plugin',)");
    write(
        root,
        "next_plugin.py",
        "pytest_plugins = ['plugin']\nimportlib.import_module(foo)",
    );
    write(root, "conftest.py", "import above");
    write(root, "tests/conftest.py", "pytest_plugins = compute()");
    let mut opts = PytestGraphOptions::new(root, &["tests/test_x.py"]);
    opts.rootdir = Some("tests".into());
    opts.import_mode = ImportMode::Importlib;
    let mut graph = PytestGraph::new(opts).unwrap();
    let c = graph.closure("tests/test_x.py").unwrap();
    assert!(!c.complete);
    assert_eq!(
        c.incomplete,
        [
            "next_plugin.py:2: computed import",
            "tests/conftest.py:1: computed pytest_plugins"
        ]
    );
    assert_eq!(
        c.paths,
        [
            "next_plugin.py",
            "normal.py",
            "plugin.py",
            "tests/conftest.py",
            "tests/test_x.py"
        ]
    );
    assert_eq!(
        graph.plugin_closure(&["normal"]).paths,
        ["ignored.py", "normal.py"]
    );
    assert_eq!(graph.affected(&["plugin.py"]).direct, ["tests/test_x.py"]);
    assert_eq!(
        graph.affected(&["next_plugin.py"]).transitive,
        ["tests/test_x.py"]
    );
}

#[test]
fn syntax_and_read_failures_retain_file_and_uncertainty() {
    let tmp = tempfile::tempdir().unwrap();
    write(tmp.path(), "bad.py", "import sys\ndef (:\n");
    let mut graph = PytestGraph::new(PytestGraphOptions::new(
        tmp.path(),
        &["missing.py", "bad.py"],
    ))
    .unwrap();
    let reasons = graph.incomplete_closures();
    assert_eq!(reasons.len(), 2);
    assert_eq!(reasons[0].0, "missing.py");
    assert!(reasons[0].1[0].contains("missing.py: cannot read"));
    assert_eq!(reasons[1].1, ["bad.py:2: does not parse"]);
    assert!(graph.closure("unknown.py").is_err());
}

#[test]
fn mapped_editables_follow_path_finder_and_exclude_environment_origins() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let site = root.join("env/lib/python3.13/site-packages");
    write(&root, "test.py", "import pkg.child, single, installed");
    write(&root, "env/pyvenv.cfg", "version=3.13");
    write(
        &site,
        "editable.pth",
        "import _finder; _finder.install()\n../../../../src",
    );
    write(
        &site,
        "_finder.py",
        &format!(
            "MAPPING = {{'pkg': '{}/lib/pkg'}}\nF.map_module('single', '{}/lib/mod.py')",
            root.display(),
            root.display()
        ),
    );
    write(&site, "installed.py", "import should_not_load");
    write(&root, "lib/pkg/__init__.py", "");
    write(&root, "lib/pkg/child.py", "");
    write(&root, "lib/mod.py", "");
    write(&root, "src/single.py", "");
    let mut opts = PytestGraphOptions::new(&root, &["test.py"]);
    opts.env = Some("env".into());
    let c = PytestGraph::new(opts).unwrap().closure("test.py").unwrap();
    for path in [
        "lib/pkg/__init__.py",
        "lib/pkg/child.py",
        "src/single.py",
        "src/installed.py",
    ] {
        assert!(c.paths.contains(&path.to_string()));
    }
    assert!(
        !c.paths
            .iter()
            .any(|p| p.starts_with("env/") || p == "lib/mod.py" || p == "should_not_load.py")
    );
}
