use super::{fixture, write};
use squeal_graph::python::{Finder, MappedModule, derive_roots};

#[test]
fn workspace_layouts_match_uv_sync_in_pth_order() {
    let root = fixture("layouts");
    let roots = derive_roots(&root);
    assert_eq!(roots.notes, Vec::<String>::new());
    assert_eq!(
        roots.pth_paths,
        [
            "vendor/pathed/src",
            "packages/sfind/lib",
            "packages/hauto/src",
            "packages/pdmb/src",
            "src",
            "packages/flitm/src",
            "packages/poet/source",
            "packages/uvflat"
        ]
        .map(|p| root.join(p))
    );
    assert_eq!(
        roots.mapped,
        [MappedModule {
            module: "sflat".into(),
            path: root.join("packages/sflat/sflat"),
            finder: Finder::Setuptools
        }]
    );
    let root = fixture("small");
    let roots = derive_roots(&root);
    assert_eq!(
        roots.pth_paths,
        [root.join("packages/other/src"), root.join("src")]
    );
    assert!(roots.notes.is_empty() && roots.mapped.is_empty());
}

#[test]
fn setup_cfg_find_and_flat_package_mapping() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "lib/foo/__init__.py", "");
    write(
        root,
        "setup.cfg",
        "[metadata]\nname=demo\n[options]\npackages=find:\n[options.packages.find]\nwhere = lib\n",
    );
    assert_eq!(derive_roots(root).pth_paths, [root.join("lib")]);
    write(
        root,
        "setup.cfg",
        "[metadata]\nname=demo\n[options]\npackages=foo\npackage_dir =\n    foo = lib/foo\n",
    );
    assert_eq!(derive_roots(root).mapped[0].path, root.join("lib/foo"));
}

#[test]
fn multiline_and_inline_tables_and_quoted_source_names() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "pyproject.toml",
        r#"
        [project]
        name = 'main'
        dependencies = [
          "pkg-one[optional] >= 1", # comments may contain ]
          'bad',
        ]
        [tool.uv.sources]
        "pkg.one" = { path = "vendor/pkg", editable = true }
        bad = { path = "../outside", editable = true }
    "#,
    );
    write(
        root,
        "vendor/pkg/pyproject.toml",
        r#"
        project.name="pkg-one"
        build-system.build-backend="hatchling.build"
        [tool.hatch.build]
        dev-mode-exact = true
        packages = ["lib/pkg_one"]
    "#,
    );
    write(root, "vendor/pkg/lib/pkg_one/__init__.py", "");
    let roots = derive_roots(root);
    assert_eq!(
        roots.notes,
        ["editable path source bad outside the worktree: ../outside"]
    );
    assert_eq!(
        roots.mapped,
        [MappedModule {
            module: "pkg_one".into(),
            path: root.join("vendor/pkg/lib/pkg_one/__init__.py"),
            finder: Finder::Editables
        }]
    );
}

#[test]
fn malformed_and_unsupported_layouts_produce_actionable_notes() {
    use squeal_graph::python::{PytestGraph, PytestGraphOptions};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "pyproject.toml", "[project\n");
    assert!(derive_roots(root).notes[0].contains("pyproject.toml does not parse"));
    write(
        root,
        "pyproject.toml",
        "[project]\nname='example'\n[build-system]\nbuild-backend='setuptools.build_meta'",
    );
    write(root, "setup.py", "raise Exception()");
    let graph = PytestGraph::new(PytestGraphOptions::new(root, &[])).unwrap();
    assert_eq!(
        graph.notes(),
        ["pytest: .: setup.py present; its code is not read, resolved with an environment only"]
    );
}

#[test]
fn workspace_then_path_dependency_preserve_finder_precedence() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(
        root,
        "pyproject.toml",
        r#"
        [project]
        name = "top"
        dependencies = ["member", "second"]
        [tool.uv.workspace]
        members = ["members/*"]
        [tool.uv.sources]
        second = {path="vendor/second", editable=true}
    "#,
    );
    for (dir, name) in [("members/a", "member"), ("vendor/second", "second")] {
        let sub = root.join(dir);
        write(
            &sub,
            "pyproject.toml",
            &format!("project.name='{name}'\nbuild-system.build-backend='setuptools.build_meta'"),
        );
        write(&sub, "shared/__init__.py", "");
    }
    let roots = derive_roots(root);
    assert_eq!(roots.mapped[0].path, root.join("members/a/shared"));
    assert_eq!(roots.mapped[1].path, root.join("vendor/second/shared"));
}

const UV_PROJECT: &str = "[project]
name = 'mine'
version = '1.0'
[build-system]
build-backend = 'uv_build'
[tool.demo]
";

#[test]
fn invalid_unused_number_disables_editable_root_until_project_is_fixed() {
    use squeal_graph::python::{ChangeKind, InvalidatedPath, PytestGraph, PytestGraphOptions};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let path = "pyproject.toml";
    write(&root, "test.py", "import hidden");
    write(&root, "src/hidden.py", "import foo");
    write(&root, "foo.py", "");
    write(&root, path, &format!("{UV_PROJECT}number = 123blah\n"));
    let roots = derive_roots(&root);
    let note = format!(
        "{} does not parse: Invalid TOML document: illegal character in numeric literal",
        root.join(path).display()
    );
    assert_eq!(roots.notes, [note.as_str()]);
    assert!(roots.pth_paths.is_empty() && roots.mapped.is_empty());
    let cold = || PytestGraph::new(PytestGraphOptions::new(&root, &["test.py"])).unwrap();
    let mut graph = cold();
    assert_eq!(graph.notes(), [format!("pytest: {note}")]);
    let missing = graph.closure("test.py").unwrap();
    assert_eq!(
        missing.paths,
        ["hidden.py", "hidden/__init__.py", "test.py"]
    );
    assert!(missing.complete && missing.incomplete.is_empty());
    assert!(graph.affected(&["foo.py"]).transitive.is_empty());

    let valid = r##"
number = +1_234 # metadata does not affect the layout
bases = [0, -0, 9_007_199_254_740_991, 0xDEAD_BEEF, 0o7_55, 0b10_01]
floats = [-0.5, 1_000.0_25e+0_2, +1E-5, 0e0, inf, +inf, -inf, nan, +nan, -nan]
local = {day = 2000-02-29, times = [07:32, 07:32:00.123456], enabled = false}
stamps = [1979-05-27T07:32:00Z, 1979-05-27 07:32:00.999-07:00, 2024-01-01t00:00:01z,
          1979-05-27T07:32:00, 2024-01-01T22:30+01:30]
continued = """first\
    second"""
text = ["123blah", '0xg', "escaped \x41\e", { nested = [true, "#", "}"] }]
"##;
    write(&root, path, &format!("{UV_PROJECT}{valid}"));
    let roots = derive_roots(&root);
    assert!(roots.notes.is_empty(), "{:?}", roots.notes);
    assert_eq!(roots.pth_paths, [root.join("src")]);
    graph.invalidate(&[InvalidatedPath {
        path,
        kind: ChangeKind::Change,
    }]);
    assert!(graph.notes().is_empty());
    let restored = graph.closure("test.py").unwrap();
    assert_eq!(restored, cold().closure("test.py").unwrap());
    assert_eq!(
        restored.paths,
        [
            "foo.py",
            "hidden.py",
            "hidden/__init__.py",
            "src/hidden.py",
            "test.py"
        ]
    );
    assert_eq!(graph.affected(&["foo.py"]).transitive, ["test.py"]);
}

#[test]
fn invalid_values_nested_in_unused_metadata_reject_the_whole_project() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    write(root, "src/hidden.py", "");
    for value in [
        "+",
        "--1",
        "00",
        "0_1",
        "1__0",
        "1_",
        "0x",
        "0b2",
        "+0o7",
        "0o8",
        "0x_1",
        "0xffg",
        "1.",
        "1e",
        "1e+",
        "1_.1",
        "1._2",
        "1e_1",
        "-infinity",
        "+nanx",
        "trueish",
        "1 2",
        "9007199254740992",
        "0x20_0000_0000_0000",
        "2023-02-29",
        "1900-02-29",
        "2024-04-31",
        "2024-00-01",
        "2024-13-01",
        "2024-01-01Z",
        "24:00:00",
        "12:60",
        "12:00:60",
        "12:00Z",
        "12:01:02.",
        "12:01:02.1_2",
        "2024-01-01T10:00+24:00",
        "2024-01-01 10:00+00:60",
        "2024-01-01T10:00:00Zjunk",
        "2024-01-01T10:00:00+0:00",
        "\"bad\x01\"",
        "'bad\x7f'",
        r#""\u+123""#,
        r#""""bad\ continuation""""#,
        "[1 2]",
        "{ x = true y = false }",
        "{ x = { y = true }, x.z = false }",
        "[\u{00a0}true]",
        "[1\r, 2]",
        "[true, # bad\x01\n false]",
    ] {
        let text = format!("{UV_PROJECT}values = [{{ nested = {value} }}]\n");
        write(root, "pyproject.toml", &text);
        let roots = derive_roots(root);
        assert_eq!(roots.notes.len(), 1, "{value}");
        assert!(
            roots.pth_paths.is_empty() && roots.mapped.is_empty(),
            "{value}"
        );
    }
}
