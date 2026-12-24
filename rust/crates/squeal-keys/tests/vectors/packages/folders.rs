//! 032-611: packages that an install copied (or hard-linked) from a folder.
//! The lockfile names the folder, not what was in it.
use crate::tree::Tree;
use squeal_keys::packages::{PackageImport, RunnerPackages, installed_dependencies};

const PNPM: &str = "node_modules/.pnpm/lock.yaml";
const INNER: &str = "node_modules/.pnpm/inner@file+..+inner/node_modules/inner";
const OUTER: &str = "node_modules/.pnpm/outer@file+..+outer/node_modules";

fn import(name: &str) -> RunnerPackages {
    RunnerPackages {
        imports: vec![PackageImport {
            from: String::new(),
            name: name.into(),
            manifest: false,
        }],
        ..Default::default()
    }
}

/// The whole install, the environment, and the segment of a file per import.
pub(super) fn keys<const N: usize>(
    tree: &Tree,
    imports: [&str; N],
) -> (String, String, [String; N]) {
    let read = installed_dependencies(tree, "").unwrap();
    let mut keys = read.dependency_keys(Some(&RunnerPackages::default()));
    let segments = imports.map(|name| keys.of(Some(&import(name))));
    (keys.installed.clone(), keys.environment.clone(), segments)
}

fn pnpm(layout: &str) -> Tree {
    let mut tree = Tree::default();
    tree.file(&format!("{INNER}/index.js"), "1");
    tree.file(&format!("{INNER}/src/deep.js"), "1");
    tree.file(&format!("{OUTER}/outer/index.js"), "");
    tree.link(
        &format!("{OUTER}/inner"),
        "../../inner@file+..+inner/node_modules/inner",
    );
    tree.link(
        "node_modules/outer",
        ".pnpm/outer@file+..+outer/node_modules/outer",
    );
    tree.file("node_modules/.pnpm/r@1.0.0/node_modules/r/index.js", "");
    tree.link("node_modules/r", ".pnpm/r@1.0.0/node_modules/r");
    tree.file("node_modules/.modules.yaml", layout);
    tree.file(
        PNPM,
        "lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      outer:
        specifier: file:../outer
        version: file:../outer
      r:
        specifier: 1.0.0
        version: 1.0.0
packages:
  inner@file:../inner:
    resolution: {directory: ../inner, type: directory}
  outer@file:../outer:
    resolution: {directory: ../outer, type: directory}
  r@1.0.0:
    resolution: {integrity: sha512-r}
snapshots:
  inner@file:../inner: {}
  outer@file:../outer:
    dependencies:
      inner: file:../inner
  r@1.0.0: {}
",
    );
    tree
}

const ISOLATED: &str = r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#;

#[test]
fn a_file_of_a_nested_pnpm_folder_package_is_in_the_keys() {
    let mut tree = pnpm(ISOLATED);
    let first = keys(&tree, ["outer", "r"]);
    for file in ["index.js", "src/deep.js", "new.json"] {
        let before = keys(&tree, ["outer", "r"]);
        tree.file(&format!("{INNER}/{file}"), "2");
        let after = keys(&tree, ["outer", "r"]);
        assert_ne!(after.0, before.0, "{file}");
        assert_ne!(after.2[0], before.2[0], "{file}");
        // The other packages of this install are as they were.
        assert_eq!((&after.1, &after.2[1]), (&first.1, &first.2[1]));
    }
    // Its own packages are separate entries of the lockfile.
    let before = keys(&tree, ["outer"]);
    tree.file(&format!("{INNER}/node_modules/.bin/x"), "2");
    assert_eq!(keys(&tree, ["outer"]), before);
}

#[test]
fn a_folder_package_counts_while_the_lockfile_is_not_trusted() {
    let mut tree = pnpm(ISOLATED);
    tree.newer = Some(INNER.into());
    assert!(installed_dependencies(&tree, "").unwrap().note.is_some());
    let before = keys(&tree, []).0;
    tree.file(&format!("{INNER}/index.js"), "2");
    assert_ne!(keys(&tree, []).0, before);
}

#[test]
fn a_folder_package_counts_in_pnpms_flat_layout() {
    let mut tree = pnpm(
        r#"{"nodeLinker":"hoisted","virtualStoreDir":".pnpm","hoistedLocations":{"inner@file:../inner":["node_modules/inner"]}}"#,
    );
    tree.file("node_modules/inner/index.js", "1");
    let before = keys(&tree, []).0;
    tree.file("node_modules/inner/index.js", "2");
    assert_ne!(keys(&tree, []).0, before);
}

#[test]
fn a_folder_package_that_npm_copied_is_in_the_keys() {
    let mut tree = Tree::default();
    tree.file("node_modules/outer/index.js", "");
    tree.file("node_modules/outer/node_modules/own/index.js", "1");
    tree.file("node_modules/inner/index.js", "1");
    tree.file("node_modules/r/index.js", "1");
    tree.file(
        "node_modules/.package-lock.json",
        r#"{"packages":{
"node_modules/outer":{"version":"1.0.0","resolved":"file:../outer","dependencies":{"inner":"file:../inner","own":"1"}},
"node_modules/outer/node_modules/own":{"version":"1.0.0","inBundle":true},
"node_modules/inner":{"version":"1.0.0","resolved":"file:../inner"},
"node_modules/r":{"version":"1.0.0","resolved":"https://example.org/r.tgz","integrity":"sha512-r"}}}"#,
    );
    for file in ["inner/index.js", "outer/node_modules/own/index.js"] {
        let before = keys(&tree, ["outer", "r"]);
        tree.file(&format!("node_modules/{file}"), "2");
        let after = keys(&tree, ["outer", "r"]);
        assert_ne!(after.0, before.0, "{file}");
        assert_ne!(after.2[0], before.2[0], "{file}");
        assert_eq!(after.2[1], before.2[1]);
    }
    // A package that its integrity describes is not read.
    let before = keys(&tree, ["outer", "r"]);
    tree.file("node_modules/r/index.js", "2");
    assert_eq!(keys(&tree, ["outer", "r"]), before);
}
