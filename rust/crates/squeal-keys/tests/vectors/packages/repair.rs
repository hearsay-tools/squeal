//! Wave 4 B1-B3: bytes from installedDependencies and dependencyKeys on
//! scratch trees, identical on Node 22.19.0 and 26.13.0.
use crate::corpus::imports;
use crate::tree::Tree;
use squeal_json::parse;
use squeal_keys::packages::{RunnerPackages, installed_dependencies};

const NPM: &str = "node_modules/.package-lock.json";
const P_LOCK: &str = r#"{"packages":{"node_modules/p":{"version":"1"}}}"#;

fn assert_patches(tree: &Tree, patches: &str, fingerprint: &str, scoped: &str) {
    let read = installed_dependencies(tree, "").unwrap();
    assert_eq!(read.patches, patches);
    assert_eq!(read.fingerprint, fingerprint);
    let keys = read.dependency_keys(Some(&RunnerPackages::default()));
    assert_eq!(keys.environment, scoped);
}

#[test]
fn linked_patch_edits_change_both_keys() {
    let mut tree = Tree::default();
    tree.file(NPM, r#"{"packages":{}}"#);
    tree.link("patches/linked", "../other");
    tree.file("other/test.patch", "x");
    assert_patches(
        &tree,
        "6f7caf72f7302e4169105fd23bb71fa3663cd67d0428db8da3774fc5f24e28aa",
        "fdfb8b3d309fc2170e78513cf4ea81c9e7085d6c0d91fb2a621122764d886c9b",
        "7b8251a16749e55039a99860db32a09290f317d11903dc4c72ef9a8c3dfa1380",
    );
    tree.file("other/test.patch", "y");
    assert_patches(
        &tree,
        "8d848a197491c8d49bd4cfd9c347eea13a8a2d5446056384ead94d42b3dbaebe",
        "a759ee9767e7c7220f09a58f7a21ee88f0c0248bd64ae8eac7425abce9daa415",
        "863bb780614763e9ebb682c31e84c9633defb06d79230ece79e8a2f52b30ada3",
    );
    // Two spellings for one directory, a file link, and names whose
    // UTF-16 order differs from both visitation order and UTF-8 order.
    tree.link("patches/also", "../other");
    tree.link("patches/a", "../other/test.patch");
    tree.file("patches/😀", "hi");
    tree.file("patches/\u{e000}", "E");
    tree.file("patches/also-a", "!");
    assert_patches(
        &tree,
        "66d481c5dcee6f6ab9c4b8c87ffab58b886e8508ba33df34303ebddb18c0ddb9",
        "68a34d2f477c9a1f6fbb9d8482f847d506e70b226a6caeb909e65530404e44da",
        "ced81b3f4d4195de23969b59b4bcc9d2bc2e570475cd855e779750999084ed83",
    );
}

#[test]
fn patch_cycles_and_escapes_do_not_certify_an_empty_install() {
    for target in ["..", "../..", "../../../other", "loop"] {
        let mut tree = Tree::default();
        tree.file(NPM, r#"{"packages":{}}"#);
        tree.link("patches/nested/loop", target);
        let Err(error) = installed_dependencies(&tree, "") else {
            panic!("accepted link to {target}");
        };
        if matches!(target, ".." | "../..") {
            // Reject on the first repeated directory, not the link hop limit.
            assert!(
                error
                    .to_string()
                    .starts_with("cycle in patch directories at ")
            );
        }
    }
}

#[test]
fn npm_census_does_not_visit_workspace_children_twice() {
    let mut tree = Tree::default();
    tree.link("node_modules/w", "../packages/w");
    tree.file("packages/w/node_modules/p/index.js", "1");
    tree.file(
        NPM,
        r#"{"packages":{
            "node_modules/w":{"link":true,"resolved":"packages/w"},
            "packages/w":{"name":"w"},
            "packages/w/node_modules/p":{"version":"1"}
        }}"#,
    );
    assert_eq!(installed_dependencies(&tree, "").unwrap().note, None);
}

fn check_imports(tree: &Tree, replacement: &str, all: &str) {
    // ModuleTable.reach on import("bad-\ud800"); import("bad-\ufffd");
    // reports both as bare imports. Exercise the wire-to-key boundary.
    let entries = imports(
        &parse(
            r#"[
        {"from":"","name":"bad-\ufffd"},
        {"from":"","name":"bad-\udc00"},
        {"from":"","name":"bad-\ud800"}
    ]"#,
        )
        .unwrap(),
    );
    let read = installed_dependencies(tree, "").unwrap();
    assert_eq!(read.note, None);
    let mut keys = read.dependency_keys(Some(&RunnerPackages::default()));
    let mut segment = |imports| {
        keys.of(Some(&RunnerPackages {
            imports,
            ..Default::default()
        }))
    };
    assert_eq!(
        segment(vec![entries[2].clone()]),
        "cd9beac7a048a4a41ac97b9397f685c4dee007914af949bc7c3614726617aaa3"
    );
    assert_eq!(
        segment(vec![entries[1].clone()]),
        "8e8b3648dc5bd3ac9fafae9b4fdf283dd4ed0a40c45daf36d6e05d0098ee6d53"
    );
    assert_eq!(segment(vec![entries[0].clone()]), replacement);
    assert_eq!(segment(entries), all);
}

fn check_absent(tree: &Tree) {
    check_imports(
        tree,
        "8701237f7ace601b55911e715ffbbd88d9a2c70bf7f8444c070e92fe5352cdf0",
        "3a1bf445b70f2e61cd5858614ee2786ee232d6eab23554de264eb72d19302b8f",
    );
}

#[test]
fn npm_lone_halves_do_not_resolve_to_replacement() {
    let mut tree = Tree::default();
    tree.file("node_modules/p/package.json", "{}");
    tree.file(
        "node_modules/p/README-a\n.js",
        r#"require("child_process")"#,
    );
    tree.file(NPM, P_LOCK);
    check_absent(&tree);
    tree.file("node_modules/bad-�/index.js", "1");
    tree.file(
        NPM,
        r#"{"packages":{"node_modules/p":{"version":"1"},"node_modules/bad-�":{"version":"1"}}}"#,
    );
    check_imports(
        &tree,
        "34506e04cabb3f08b1082bf145ab7334fcea5b6bee809637f5a900b454a60f59",
        "762cc5fbc00131e98bb49a526edf469a7c5a07d6d2a41a725d9a0c53c77f4322",
    );
}

#[test]
fn pnpm_lone_halves_do_not_resolve_to_replacement() {
    let mut tree = Tree::default();
    tree.file(
        "node_modules/.modules.yaml",
        r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#,
    );
    let lock = "node_modules/.pnpm/lock.yaml";
    tree.file(lock, "lockfileVersion: '9.0'\nimporters:\n  .: {}\n");
    check_absent(&tree);
    tree.file("node_modules/bad-�/index.js", "1");
    tree.file(
        "node_modules/.pnpm/bad-�@1/node_modules/bad-�/index.js",
        "1",
    );
    tree.file(
        lock,
        "lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      bad-�:
        version: 1
packages:
  bad-�@1:
    resolution: {integrity: sha512-bad}
snapshots:
  bad-�@1: {}
",
    );
    check_imports(
        &tree,
        "0919ed30279032fc53e77638636eb9808cf8a3f4f36878d320f52698c3b1cf08",
        "03e4f29ed5d8f0d9da7fc59575c6888040da38c23e1116fffaad19a644e93d98",
    );
}

#[test]
fn readme_suffix_stops_at_js_line_terminators() {
    let fingerprint = "d42ab05e6b1cb11327447c6c8e470727e3aeef5dc0d8d0b355186ef6ab17e99d";
    let whole = format!("whole:{fingerprint}");
    let types = "9fe6716d7446bb0633341b70705c413db81c5dda9a188c27315413086b7dfe57";
    let mut test = super::packages(&["p"]);
    test.imports[0].from.clear();
    for (suffix, expected) in [
        ("", types),
        ("\u{85}", types),
        ("\n", &whole),
        ("\r", &whole),
        ("\u{2028}", &whole),
        ("\u{2029}", &whole),
    ] {
        let mut tree = Tree::default();
        tree.file("node_modules/p/package.json", "{}");
        tree.file(
            &format!("node_modules/p/README-a{suffix}.js"),
            r#"require("child_process")"#,
        );
        tree.file(NPM, P_LOCK);
        let read = installed_dependencies(&tree, "").unwrap();
        assert_eq!(read.fingerprint, fingerprint);
        let mut keys = read.dependency_keys(Some(&RunnerPackages::default()));
        assert_eq!(keys.of(Some(&test)), expected, "suffix {suffix:?}");
    }
}
