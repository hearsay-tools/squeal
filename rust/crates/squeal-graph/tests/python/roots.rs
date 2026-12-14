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

mod atoms;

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
