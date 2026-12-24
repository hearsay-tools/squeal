mod folders;
mod linked;
mod repair;

use super::tree::Tree;
use squeal_keys::packages::{
    EntryKind, Fingerprints, InstallSource, PackageImport, RunnerPackages, installed_dependencies,
};
use std::{cell::Cell, io};

fn packages(names: &[&str]) -> RunnerPackages {
    RunnerPackages {
        imports: names
            .iter()
            .map(|name| PackageImport {
                from: "app/test".into(),
                name: (*name).into(),
                manifest: false,
            })
            .collect(),
        ..Default::default()
    }
}

// Values from Node 26.13 installedDependencies and dependencyKeys on this
// tree. npm's two corpus cases check whole installs, not scoped segments.
#[test]
fn npm_nested_install_links_cycles_and_binary_patches() {
    let mut tree = Tree::default();
    let mut environment = packages(&["r"]);
    environment.runner.clone_from(&environment.imports);
    let test = packages(&["@s/a", "r", "w", "absent", "t"]);
    let missing = installed_dependencies(&tree, "app/test").unwrap();
    assert_eq!(missing.fingerprint, "none");
    assert_eq!(missing.patches, "none");
    assert_eq!(
        missing.dependency_keys(Some(&environment)).of(Some(&test)),
        ""
    );
    tree.file("app/node_modules/@s/a/index.js", "export {}");
    tree.file("app/node_modules/@s/a/node_modules/b/index.js", "");
    tree.file("app/node_modules/t/src/types.d.ts", "");
    tree.file("app/node_modules/r/index.js", "require(\"cluster\")");
    tree.file("app/node_modules/pub/src/a.ts", "__require (\"module\")");
    tree.link("app/node_modules/w", "../packages/w");
    tree.file("app/patches/n/z", [255, 0, 1]);
    tree.file("app/patches/a", "abc");
    let lock = "app/node_modules/.package-lock.json";
    tree.file(lock, "{");
    let malformed = installed_dependencies(&tree, "app/test").unwrap();
    let fallback = "2250cceb117ca078ab5f9757b86750c7b4d5121615cd76392d861a71c36bdf78";
    assert_eq!(malformed.fingerprint, fallback);
    assert_eq!(
        malformed
            .note
            .as_ref()
            .and_then(squeal_json::JsString::as_str),
        Some(
            "app/node_modules/.package-lock.json does not describe the installed packages (not valid JSON); dependencies are keyed by their package.json files until npm rewrites it"
        )
    );
    assert_eq!(
        malformed
            .dependency_keys(Some(&environment))
            .of(Some(&test)),
        ""
    );
    tree.file(lock, r#"{"version":"3","name":"app","packages":{
        "":{"version":"6"},"node_modules/r":{"version":"2"},"node_modules/pub":{"version":"3"},
        "node_modules/@s/a":{"version":"1","resolved":"file:../other","dependencies":{"b":"*"},"optionalDependencies":{"c":"*"}},
        "node_modules/@s/a/node_modules/b":{"integrity":"sha512-\ud800","peerDependencies":{"@s/a":"1"}},
        "node_modules/t":{"version":"4"},"node_modules/w":{"link":true,"resolved":"packages/w"},
        "packages/w":{"name":"w","version":"2"},"../other":{"version":"5"}}}"#);
    let read = installed_dependencies(&tree, "app/test").unwrap();
    assert_eq!(read.note, None);
    // Not Node's values where @s/a counts: npm copied it from ../other, and
    // since 032-611 its files are in the keys.
    assert_eq!(
        read.fingerprint,
        "9887ccafe2b683034ba532c7ce5679494aafc56581ec586a901e140b99fe4f39"
    );
    assert_eq!(
        read.patches,
        "321a8a7cba7e90b88c4aa14b1ba9add90ddccc084c3274f1d70f6b1ab0a9339d"
    );
    let mut keys = read.dependency_keys(Some(&environment));
    assert_eq!(
        keys.environment,
        "f949b0f2b15a9b494610e4d309117f5ccc713787eaf5b275bf5884d9613089be"
    );
    assert_eq!(
        keys.of(Some(&test)),
        "45fa3b4ee6460535795e07fcbe6ca0248dcf13dc3cfa088d5a5b24887eefb7d1"
    );
    let mut manifest = packages(&["@s/a"]);
    manifest.imports[0].manifest = true;
    assert_eq!(
        keys.of(Some(&manifest)),
        "839d0ed7b19e99118f7fea81499eb09fe2058f4ca34da5088d47fa67a86a5786"
    );
    let whole = format!("whole:{}", keys.installed);
    assert_eq!(keys.of(Some(&packages(&["pub"]))), whole);
    assert_eq!(keys.of(None), whole);
    drop(keys);
    tree.newer = Some("app/node_modules/t".into());
    let stale = installed_dependencies(&tree, "app/test").unwrap();
    assert_eq!(
        stale.fingerprint,
        "10e6bc5fcebaa49526345ee4db24ebc083b86b66f56e208e96f048f1ea003eff"
    );
    assert!(
        stale
            .note
            .unwrap()
            .as_str()
            .unwrap()
            .contains("newer than it: node_modules/t")
    );
}

// Node 26.13, same TS readers as above. These links are symlinks in the
// oracle tree, unlike the directory stand-ins of the validity corpus.
#[test]
fn pnpm_scoped_link_or_missing_or_installed_despite_skip() {
    const LOCK: &str = "node_modules/.pnpm/lock.yaml";
    const TEXT: &str = "lockfileVersion: '9.0'
importers:
  .: {}
  app:
    dependencies:
      '@s/A':
        version: 1
      lib:
        specifier: workspace:^1
        version: link:../lib
    optionalDependencies:
      opt:
        version: 2
packages:
  '@s/A@1':
    resolution: {tarball: abc, integrity: sha512-a}
snapshots:
  '@s/A@1': {}
";
    let mut tree = Tree::default();
    let env = RunnerPackages::default();
    let test = packages(&["@s/A", "lib", "absent"]);
    tree.file(
        "node_modules/.modules.yaml",
        r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm","skipped":["opt@2"]}"#,
    );
    let folder = "node_modules/.pnpm/@s+A@1_72a32f7bc7737d753e7781e600bce801/node_modules/@s/A";
    tree.file(&format!("{folder}/index.mjs"), "");
    tree.link("app/node_modules/lib", "../../lib");
    tree.file(LOCK, TEXT);
    let missing = installed_dependencies(&tree, "app/test").unwrap();
    assert_eq!(
        missing.fingerprint,
        "325d165e95ae3ba208044e8ab470160986a09039e258569a35b73cb819241feb"
    );
    assert!(
        missing
            .note
            .as_ref()
            .unwrap()
            .as_str()
            .unwrap()
            .contains("missing: app/node_modules/@s/A")
    );
    assert_eq!(missing.dependency_keys(Some(&env)).of(Some(&test)), "");
    tree.link("app/node_modules/@s/A", &format!("../../../{folder}"));
    for specifier in ["workspace:^1", "workspace:^2"] {
        tree.file(LOCK, TEXT.replace("workspace:^1", specifier));
        let read = installed_dependencies(&tree, "app/test").unwrap();
        assert_eq!(read.note, None);
        assert_eq!(
            read.fingerprint,
            "0fe721717f7d16f496bd0cc3b88257950aa1d34bd42278c4fecca89440456169"
        );
        let mut keys = read.dependency_keys(Some(&env));
        assert_eq!(
            keys.environment,
            "74d5a3b349d207a7117da1136f3dab78e7088f0555a012cdf10c122481f3386f"
        );
        assert_eq!(
            keys.of(Some(&test)),
            "97fb270790578ba4a7a6407d71fedf7785ae566a9b0046be5dc98b261c8df1bf"
        );
    }
    tree.file(LOCK, TEXT.replace("version: 1", "version: [1]"));
    let malformed = installed_dependencies(&tree, "app/test").unwrap();
    assert_eq!(malformed.note, None);
    assert_eq!(
        malformed.fingerprint,
        "2e0c4579b2c5403b3918492a5088a5563a632145dc844c11db7ce30834740718"
    );
    assert_eq!(malformed.dependency_keys(Some(&env)).of(Some(&test)), "");
    tree.file("app/node_modules/opt/package.json", r#"{"name":"opt"}"#);
    tree.file("app/node_modules/unlisted/package.json", "{");
    tree.file(LOCK, TEXT);
    tree.newer = Some("app/node_modules/lib".into());
    let stale = installed_dependencies(&tree, "app/test").unwrap();
    assert_eq!(
        stale.fingerprint,
        "cc5f6fb8f7acea5e5baf2e3abf3411a5cb632dd09de9c937f094d5fca2309975"
    );
    assert_eq!(
        stale.note.as_ref().and_then(squeal_json::JsString::as_str),
        Some(
            "node_modules/.pnpm/lock.yaml does not describe the installed packages (not listed in it: app/node_modules/unlisted; newer than it: app/node_modules/lib; installed though skipped: app/node_modules/opt); dependencies are keyed by their package.json files until pnpm rewrites it"
        )
    );
}

#[test]
fn escaped_npm_location_does_not_match_a_replacement_character_directory() {
    // Node's readdir returns U+FFFD, not JSON.parse's lone high surrogate.
    let mut tree = Tree::default();
    tree.file("node_modules/\u{fffd}/index.js", "");
    tree.file(
        "node_modules/.package-lock.json",
        r#"{"packages":{"node_modules/\ud800":{}}}"#,
    );
    let read = installed_dependencies(&tree, "").unwrap();
    assert_eq!(
        read.fingerprint,
        "48ea9400c6ca4f31a5d79a4cc22da1dec59a3ea18124e6b141f84df2d7aae415"
    );
    assert_eq!(
        squeal_json::to_string(&read.note.into()),
        r#""node_modules/.package-lock.json does not describe the installed packages (not listed in it: node_modules/�; missing: node_modules/\ud800); dependencies are keyed by their package.json files until npm rewrites it""#
    );
}

#[test]
fn last_snapshot_for_a_virtual_store_folder_wins_in_lockfile_order() {
    // pnpmFolderName substitutes '+' for both ':' and '/'. Node 26.13
    // resolves the same Vite entry differently in the two snapshot orders.
    let mut tree = Tree::default();
    let from = "node_modules/.pnpm/a@file+dir+pkg";
    tree.file(&format!("{from}/node_modules/a/index.js"), "");
    tree.file(
        "node_modules/.modules.yaml",
        r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#,
    );
    let mut test = packages(&["a"]);
    test.imports[0].from = from.into();
    let text = "lockfileVersion: '9.0'
importers:
  .: {}
packages:
  a@file:dir+pkg:
    resolution: {integrity: one}
  a@file:dir/pkg:
    resolution: {integrity: two}
snapshots:
";
    for (first, last, expected) in [
        (
            '+',
            '/',
            "34c664b40654c36e5f8b4141c897fc32bb4533302228cd5f8da846dc7a5f798d",
        ),
        (
            '/',
            '+',
            "9fc189f5b49a1cae3de85dffe88f9bba0f1f01a48169bcbfe6ae416da38a784e",
        ),
    ] {
        tree.file(
            "node_modules/.pnpm/lock.yaml",
            format!("{text}  a@file:dir{first}pkg: {{}}\n  a@file:dir{last}pkg: {{}}\n"),
        );
        let read = installed_dependencies(&tree, "").unwrap();
        assert_eq!(read.note, None);
        let mut keys = read.dependency_keys(Some(&RunnerPackages::default()));
        assert_eq!(keys.of(Some(&test)), expected);
    }
}

struct Counted<'a>(&'a Tree, Cell<usize>);
impl InstallSource for Counted<'_> {
    fn read(&self, path: &str) -> io::Result<Option<Vec<u8>>> {
        self.0.read(path)
    }
    fn entries(&self, dir: &str) -> io::Result<Vec<(String, EntryKind)>> {
        self.1.set(self.1.get() + 1);
        self.0.entries(dir)
    }
    fn patch_directory_id(&self, path: &str) -> io::Result<Option<String>> {
        self.0.patch_directory_id(path)
    }
    fn modified(&self, path: &str) -> io::Result<Option<f64>> {
        self.0.modified(path)
    }
    fn read_link(&self, path: &str) -> io::Result<String> {
        self.0.read_link(path)
    }
}

/// 032-525: every hook compares the install of every project, twice.
#[test]
fn projects_that_share_an_install_walk_it_once() {
    let lock = |v: &str| format!(r#"{{"packages":{{"node_modules/a":{{"version":"{v}"}}}}}}"#);
    let mut tree = Tree::default();
    tree.file("node_modules/a/index.js", "");
    tree.file("node_modules/.package-lock.json", lock("1"));
    // The same lockfile text describes another folder here.
    tree.file("own/node_modules/a/index.js", "");
    tree.file("own/node_modules/b/index.js", "");
    tree.file("own/node_modules/.package-lock.json", lock("1"));
    let projects = ["", "one", "two/deep", "own", "own/test"];
    let expected = projects.map(|p| installed_dependencies(&tree, p).unwrap().fingerprint);
    assert_ne!(expected[0], expected[3]);

    let source = Counted(&tree, Cell::new(0));
    installed_dependencies(&source, "").unwrap();
    installed_dependencies(&source, "own").unwrap();
    let once = source.1.replace(0);
    let mut fingerprints = Fingerprints::default();
    let shared = projects.map(|p| fingerprints.of(&source, p).unwrap());
    assert_eq!(shared, expected);
    assert_eq!(source.1.get(), once);
    assert_eq!(
        Fingerprints::default().of(&Tree::default(), "x").unwrap(),
        "none"
    );
}
