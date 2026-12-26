//! 032-613: the packages are a link to an install outside the worktree. Then
//! every link in it leads out of the worktree, and only some to a folder that
//! somebody works in.
use super::*;

const LAYOUT: &str = r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#;

/// What pnpm leaves in `at` for the packages `r` and `user`, and for `lib`,
/// which is a link to the folder `lib` beside `at`. The lockfile names a second
/// project that is not there, so Squeal reads the folders in place of the graph.
fn pnpm(t: &Tree, at: &str) {
    let store = format!("{at}/node_modules/.pnpm");
    for (name, uses) in [("r", None), ("user", Some("r"))] {
        let own = format!("{store}/{name}@1.0.0/node_modules");
        t.write(&format!("{own}/{name}/index.js"), "1");
        if let Some(uses) = uses {
            t.link(
                &format!("{own}/{uses}"),
                format!("../../{uses}@1.0.0/node_modules/{uses}"),
            );
        }
        let target = format!(".pnpm/{name}@1.0.0/node_modules/{name}");
        t.link(&format!("{at}/node_modules/{name}"), target);
    }
    t.link(&format!("{at}/node_modules/lib"), "../lib");
    t.write(&format!("{at}/node_modules/.modules.yaml"), LAYOUT);
    t.write(
        &format!("{store}/lock.yaml"),
        "lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      lib:
        specifier: link:lib
        version: link:lib
      r:
        specifier: 1.0.0
        version: 1.0.0
      user:
        specifier: 1.0.0
        version: 1.0.0
  packages/none:
    dependencies:
      r:
        specifier: 1.0.0
        version: 1.0.0
packages:
  r@1.0.0:
    resolution: {integrity: sha512-r}
  user@1.0.0:
    resolution: {integrity: sha512-user}
snapshots:
  r@1.0.0: {}
  user@1.0.0:
    dependencies:
      r: 1.0.0
",
    );
}

/// What npm's linked strategy leaves there: its store is in `node_modules` too.
fn npm(t: &Tree, at: &str) {
    let store = "node_modules/.store/r@1.0.0/node_modules/r";
    t.write(&format!("{at}/{store}/index.js"), "1");
    t.link(
        &format!("{at}/node_modules/r"),
        store.strip_prefix("node_modules/").unwrap(),
    );
    t.link(&format!("{at}/node_modules/lib"), "../lib");
    let lock = r#"{"packages":{"lib":{},"node_modules/lib":{"resolved":"lib","link":true},"node_modules/r":{"resolved":"node_modules/.store/r@1.0.0/node_modules/r","link":true}}}"#;
    t.write(&format!("{at}/{NPM}"), lock);
}

fn fingerprint(t: &Tree) -> io::Result<String> {
    let disk = t.observe();
    let found = installed_dependencies(&disk, "")?.fingerprint;
    disk.finish()?;
    Ok(found)
}

/// Which of these files is in the key: it is another one after a write there.
fn counts<const N: usize>(t: &Tree, files: [&str; N]) -> io::Result<[bool; N]> {
    let mut found = [false; N];
    for (found, file) in found.iter_mut().zip(files) {
        let before = fingerprint(t)?;
        t.write(file, "another text");
        *found = fingerprint(t)? != before;
    }
    Ok(found)
}

const R: &str = "../main/node_modules/.pnpm/r@1.0.0/node_modules/r/index.js";
const USER: &str = "../main/node_modules/.pnpm/user@1.0.0/node_modules/user/index.js";

#[test]
fn a_package_of_a_linked_install_is_no_linked_folder() -> io::Result<()> {
    let t = Tree::new("shared-pnpm");
    pnpm(&t, "../main");
    t.write("../main/lib/index.js", "1");
    t.link("../hop", "main");
    for target in ["../main/node_modules", "../hop/node_modules"] {
        t.link("node_modules", target);
        let files = [R, USER, "../main/lib/index.js"];
        assert_eq!(counts(&t, files)?, [false, false, true], "{target}");
        for file in files {
            t.write(file, "1");
        }
        fs::remove_file(t.0.join("node_modules"))?;
    }
    Ok(())
}

#[test]
fn a_package_of_a_linked_npm_store_is_no_linked_folder() -> io::Result<()> {
    let t = Tree::new("shared-npm");
    npm(&t, "../main");
    t.write("../main/lib/index.js", "1");
    t.link("node_modules", "../main/node_modules");
    let store = "../main/node_modules/.store/r@1.0.0/node_modules/r/index.js";
    let files = [store, "../main/lib/index.js"];
    assert_eq!(counts(&t, files)?, [false, true]);
    Ok(())
}

/// Only a project's own `node_modules` is a link, to a store that the packages
/// of this worktree are not in.
#[test]
fn a_package_in_the_store_of_another_install_is_no_linked_folder() -> io::Result<()> {
    let t = Tree::new("shared-other");
    pnpm(&t, "../main");
    pnpm(&t, ".");
    t.write("lib/index.js", "1");
    t.write("../main/lib/index.js", "1");
    let copied = "../main/node_modules/.pnpm/c@file+c/node_modules/c";
    t.write(&format!("{copied}/index.js"), "1");
    t.link(
        "../main/packages/none/node_modules/c",
        format!("../../../{}", &copied[8..]),
    );
    for name in ["r", "user"] {
        let store = format!("../../../node_modules/.pnpm/{name}@1.0.0/node_modules/{name}");
        t.link(&format!("../main/packages/none/node_modules/{name}"), store);
    }
    t.link("../main/packages/none/node_modules/lib", "../../../lib");
    t.link(
        "packages/none/node_modules",
        "../../../main/packages/none/node_modules",
    );
    let copied = format!("{copied}/index.js");
    let files = [R, USER, "../main/lib/index.js", &copied];
    assert_eq!(counts(&t, files)?, [false, false, true, true]);
    Ok(())
}

/// A folder that a package links to can have such an install itself.
#[test]
fn a_linked_folder_with_a_linked_install_is_one_folder() -> io::Result<()> {
    let t = Tree::new("shared-nested");
    pnpm(&t, "../main");
    t.write("../main/lib/index.js", "1");
    t.write("../dep/index.js", "1");
    t.link("../dep/node_modules", "../main/node_modules");
    t.link("node_modules/dep", "../../dep");
    let lock = r#"{"packages":{"../dep":{},"node_modules/dep":{"resolved":"../dep","link":true}}}"#;
    t.write(NPM, lock);
    let files = [R, USER, "../dep/index.js", "../main/lib/index.js"];
    assert_eq!(counts(&t, files)?, [false, false, true, true]);
    Ok(())
}
