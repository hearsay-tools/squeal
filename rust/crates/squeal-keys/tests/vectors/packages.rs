use super::tree::Tree;
use squeal_keys::packages::{PackageImport, RunnerPackages, installed_dependencies};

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
        malformed.note.as_deref(),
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
    assert_eq!(
        read.fingerprint,
        "32800f91d2aba3ec3f7a045f9fc43623f8f72256c0196fc3737e1f79436c1f23"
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
        "a8aea530eed32d92f43a9a06f93c552574973711436f5c60c883a18132e8e038"
    );
    let mut manifest = packages(&["@s/a"]);
    manifest.imports[0].manifest = true;
    assert_eq!(
        keys.of(Some(&manifest)),
        "311b6094207f549721557d5ca74e12041d82d45c4a7635b964e02bfb410b6b4f"
    );
    let whole = format!("whole:{}", keys.installed);
    assert_eq!(keys.of(Some(&packages(&["pub"]))), whole);
    assert_eq!(keys.of(None), whole);
    drop(keys);
    tree.newer = Some("app/node_modules/t".into());
    let stale = installed_dependencies(&tree, "app/test").unwrap();
    assert_eq!(stale.fingerprint, fallback);
    assert!(
        stale
            .note
            .unwrap()
            .contains("newer than it: node_modules/t")
    );
}
