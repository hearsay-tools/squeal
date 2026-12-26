//! 032-880, 032-613: a project with a link that leads outside, and a package that
//! a workspace folder has as a link. The key of a test that imports the package
//! has its folder, so an edit there is known.
use super::*;
use squeal_keys::packages::{PackageImport, RunnerPackages};
use std::{fs, os::unix::fs::symlink, path::Path};

const NPM: &str = r#"{"packages":{"packages/p":{},
"packages/p/node_modules/lib":{"resolved":"../LIB","link":true}}}"#;
const PNPM: &str = "lockfileVersion: '9.0'
importers:
  .: {}
  packages/p:
    dependencies:
      lib:
        specifier: link:../../../LIB
        version: link:../../../LIB
";

fn imports(name: &str) -> Option<RunnerPackages> {
    Some(RunnerPackages {
        imports: vec![PackageImport {
            from: "packages/p".into(),
            name: name.into(),
            manifest: false,
        }],
        ..RunnerPackages::default()
    })
}

/// `lock` is where the install says what it has. Each of the two tests loaded a
/// file of `lib`, and only `a` imports it as a package.
fn workspace(lock: &str, text: &str) {
    let mut t = Fixture::new();
    let lib = t.env.root().with_extension("lib");
    let docs = t.env.root().with_extension("docs");
    for dir in [&lib, &docs] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("x.js"), "1").unwrap();
    }
    symlink(&docs, t.env.root().join("docs")).unwrap();
    t.environments[0].packages = Some(RunnerPackages::default());
    let mut observed = vec![];
    for (test, name) in [("a", "lib"), ("b", "none")] {
        t.add(test, &[]);
        t.closures.last_mut().unwrap().packages = imports(name);
        observed.push(object! {
            "testFile"=>file(test).json(), "paths"=>array![], "directories"=>array![],
            "outside"=>array![lib.join("x.js").to_str().unwrap()]
        });
    }
    let modules = t.env.root().join("packages/p/node_modules");
    fs::create_dir_all(&modules).unwrap();
    symlink(&lib, modules.join("lib")).unwrap();
    let name = lib.file_name().unwrap().to_str().unwrap();
    let layout = r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#;
    t.write("node_modules/.modules.yaml", layout);
    t.write(lock, &text.replace("LIB", name));
    t.pass();
    let report = object! {"observed"=>squeal_json::Value::from(observed)};
    t.keying.learn(&mut t.ledger, &report).unwrap();
    let index = t.index();
    let why = |test| index.get(&t.ledger, &file(test)).unwrap().outside.clone();
    assert_eq!(why("a"), None, "{lock}");
    let other = why("b").unwrap();
    assert!(other.ends_with("a file outside the project"), "{other}");
    let other = index.get(&t.ledger, &file("b")).unwrap();
    assert_eq!(other.view, None);
    fs::write(lib.join("x.js"), "2").unwrap();
    t.pass();
    let after = t.index();
    assert_ne!(t.key(&index, "a"), t.key(&after, "a"), "{lock}");
    for dir in [&lib, &docs] {
        fs::remove_dir_all(dir as &Path).unwrap();
    }
}

#[test]
fn a_linked_package_of_a_workspace_folder_costs_no_result() {
    workspace("node_modules/.package-lock.json", NPM);
    workspace("node_modules/.pnpm/lock.yaml", PNPM);
}

/// Then the install of the project does not know the package.
#[test]
fn a_linked_package_of_an_install_further_in_costs_the_result() {
    let mut t = Fixture::new();
    let lib = t.env.root().with_extension("lib");
    fs::create_dir_all(&lib).unwrap();
    fs::write(lib.join("x.js"), "1").unwrap();
    symlink("/", t.env.root().join("docs")).unwrap();
    t.environments[0].packages = Some(RunnerPackages::default());
    t.add("a", &[]);
    t.closures[0].packages = imports("lib");
    let modules = t.env.root().join("packages/p/node_modules");
    fs::create_dir_all(&modules).unwrap();
    symlink(&lib, modules.join("lib")).unwrap();
    t.write("node_modules/.package-lock.json", r#"{"packages":{}}"#);
    let own = r#"{"packages":{"node_modules/lib":{"resolved":"../lib","link":true}}}"#;
    t.write("packages/p/node_modules/.package-lock.json", own);
    t.pass();
    let row = object! {
        "testFile"=>file("a").json(), "paths"=>array![], "directories"=>array![],
        "outside"=>array![lib.join("x.js").to_str().unwrap()]
    };
    let report = object! {"observed"=>array![row]};
    t.keying.learn(&mut t.ledger, &report).unwrap();
    let index = t.index();
    let key = index.get(&t.ledger, &file("a")).unwrap();
    assert!(key.outside.is_some() && key.view.is_none());
    fs::remove_dir_all(lib).unwrap();
}
