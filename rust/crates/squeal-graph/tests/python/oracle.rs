use super::{small, write};
use squeal_graph::python::{PytestGraph, PytestGraphOptions, SearchSource};

#[test]
fn synced_and_derived_closures_match_including_all_candidates() {
    let (tmp, files) = small();
    let root = tmp.path().canonicalize().unwrap();
    let mut opts = PytestGraphOptions::new(&root, &[]);
    opts.test_files = files.clone();
    let mut bare = PytestGraph::new(opts.clone()).unwrap();
    for file in &files {
        let closure = bare.closure(file).unwrap();
        let present: Vec<_> = closure
            .paths
            .iter()
            .filter(|p| root.join(p).is_file())
            .map(String::as_str)
            .collect();
        assert_eq!(present, oracle(file), "{file}");
    }
    opts.env = Some(root.join(".venv"));
    for minor in ["3.10", "3.13"] {
        write(&root, ".venv/pyvenv.cfg", &format!("version = {minor}.4"));
        let site = root.join(format!(".venv/lib/python{minor}/site-packages"));
        write(&site, "_app.pth", "../../../../src");
        write(&site, "__other.pth", "../../../../packages/other/src");
        write(&site, "pytest/__init__.py", "import not_in_worktree");
        let synced = PytestGraph::new(opts.clone()).unwrap();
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
    for path in [
        "src/app/fast_impl.py",
        "packages/other/src/acme/__init__.py",
        "app.py",
    ] {
        assert!(unit.paths.iter().any(|p| p == path), "{path}");
    }
    let plugin = bare.plugin_closure(&["other.plugin"]);
    assert!(plugin.complete);
    for p in ["other/__init__.py", "other/calc.py", "other/plugin.py"] {
        assert!(plugin.paths.contains(&format!("packages/other/src/{p}")));
    }
    assert!(!plugin.paths.contains(&"tests/conftest.py".into()));
}

// Real files from test/fixtures/pytest/ast_graph.py --skip-type-checking on
// CPython 3.12.3 with packages/other/src and src appended to sys.path. Follow
// each test's conftest chain and its pytest_plugins as oracle.test.ts does.
fn oracle(file: &str) -> Vec<&str> {
    let mut files = vec![file];
    if file.starts_with("tests/") {
        files.extend([
            "src/app/__init__.py",
            "src/app/helpers.py",
            "src/app/version.py",
            "tests/__init__.py",
            "tests/conftest.py",
            "tests/plugins/__init__.py",
            "tests/plugins/extra.py",
        ]);
    }
    match file {
        "outcomes/test_collection_error.py" => {
            files.extend(["src/app/__init__.py", "src/app/version.py"])
        }
        "outcomes/test_pass.py" => files.extend([
            "src/app/__init__.py",
            "src/app/helpers.py",
            "src/app/version.py",
        ]),
        "tests/test_resources.py" => files.push("src/app/resources.py"),
        "tests/unit/test_core.py" => files.extend([
            "packages/other/src/acme/ns/mod.py",
            "packages/other/src/other/__init__.py",
            "packages/other/src/other/calc.py",
            "src/app/core.py",
            "src/app/dunder_literal.py",
            "src/app/dyn_literal.py",
            "src/app/lazy.py",
            "src/app/slow_impl.py",
            "src/app/util/__init__.py",
            "src/app/util/base.py",
            "src/app/util/numbers.py",
            "src/app/util/strings.py",
            "tests/unit/__init__.py",
            "tests/unit/_support.py",
            "tests/unit/conftest.py",
        ]),
        _ => {}
    }
    files.sort();
    files
}
