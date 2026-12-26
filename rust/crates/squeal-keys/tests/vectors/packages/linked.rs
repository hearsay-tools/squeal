//! 032-613: packages that are a link to a folder outside the worktree.
use super::folders::keys;
use crate::tree::Tree;
use squeal_keys::{
    digest::sha256_text,
    packages::{PackageImport, RunnerPackages, installed_dependencies},
};

const NPM: &str = "node_modules/.package-lock.json";
const LAYOUT: &str = r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#;

/// `lib` and `other` use `third`, which uses `lib` again. `lib` has an install
/// of its own, and is a repository.
fn disk(at: &str) -> Tree {
    let mut disk = Tree::default();
    disk.whole = true;
    for name in ["lib", "other", "third"] {
        disk.file(&format!("{at}/{name}/index.js"), "1");
        let uses = if name == "third" { "lib" } else { "third" };
        disk.link(
            &format!("{at}/{name}/node_modules/{uses}"),
            &format!("../../{uses}"),
        );
        let lock = format!(
            r#"{{"packages":{{"../{uses}":{{}},"node_modules/{uses}":{{"resolved":"../{uses}","link":true}}}}}}"#
        );
        disk.file(&format!("{at}/{name}/{NPM}"), lock);
    }
    disk
}

fn beside(disk: Tree) -> Tree {
    let mut tree = Tree::default();
    tree.outside = Some(Box::new(disk));
    tree
}

fn npm(at: &str) -> Tree {
    let mut tree = beside(disk(at));
    for name in ["lib", "other"] {
        tree.link(&format!("node_modules/{name}"), &format!("/{at}/{name}"));
    }
    tree.file("node_modules/r/index.js", "1");
    tree.file(
        NPM,
        r#"{"packages":{
"../lib":{"version":"1.0.0"},
"../other":{"version":"1.0.0"},
"node_modules/lib":{"resolved":"../lib","link":true},
"node_modules/other":{"resolved":"../other","link":true},
"node_modules/r":{"version":"1.0.0","resolved":"https://example.org/r.tgz","integrity":"sha512-r"}}}"#,
    );
    tree
}

fn pnpm(layout: &str) -> Tree {
    let mut tree = beside(disk("w"));
    const STORE: &str = "node_modules/.pnpm";
    tree.link("node_modules/lib", "/w/lib");
    tree.link("node_modules/r", ".pnpm/r@1.0.0/node_modules/r");
    tree.file(&format!("{STORE}/r@1.0.0/node_modules/r/index.js"), "");
    tree.link("node_modules/user", ".pnpm/user@1.0.0/node_modules/user");
    let user = format!("{STORE}/user@1.0.0/node_modules");
    tree.file(&format!("{user}/user/index.js"), "");
    tree.link(&format!("{user}/other"), "/w/other");
    tree.file("node_modules/.modules.yaml", layout);
    tree.file(
        "node_modules/.pnpm/lock.yaml",
        "lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      lib:
        specifier: link:../lib
        version: link:../lib
      r:
        specifier: 1.0.0
        version: 1.0.0
      user:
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
      other: link:../other
",
    );
    tree
}

/// Which of `imports` has another segment after `path` changed out there.
fn moved<const N: usize>(tree: &mut Tree, imports: [&str; N], path: &str) -> [bool; N] {
    let before = keys(tree, imports);
    let outside = tree.outside.as_mut().unwrap();
    outside.file(&format!("w/{path}"), format!("{before:?}"));
    let after = keys(tree, imports);
    assert_eq!(after.1, before.1, "the environment, {path}");
    let moved = std::array::from_fn(|i| after.2[i] != before.2[i]);
    assert_eq!(after.0 != before.0, moved.contains(&true), "{path}");
    moved
}

#[test]
fn a_change_behind_a_link_moves_the_keys_of_what_uses_it() {
    let mut npm = npm("w");
    let mut pnpm = pnpm(LAYOUT);
    for tree in [&npm, &pnpm] {
        assert!(installed_dependencies(tree, "").unwrap().note.is_none());
    }
    for (path, wanted) in [
        ("lib/index.js", [true, true, false]),
        ("lib/src/new.js", [true, true, false]),
        ("other/index.js", [false, true, false]),
        ("third/index.js", [true, true, false]),
        ("lib/node_modules/.package-lock.json", [true, true, false]),
        ("lib/.git/index", [false, false, false]),
        ("lib/node_modules/.vite/x", [false, false, false]),
    ] {
        assert_eq!(moved(&mut npm, ["lib", "other", "r"], path), wanted);
        assert_eq!(moved(&mut pnpm, ["lib", "user", "r"], path), wanted);
    }
}

/// Which linked folders a key has. Two are in the key of whoever imports `lib`,
/// as it links to `third`.
#[test]
fn a_key_follows_the_folders_that_its_packages_lead_to() {
    let mut yarn = beside(disk("w"));
    yarn.link("node_modules/lib", "/w/lib");
    yarn.file("node_modules/.yarn-integrity", "{}");
    let import = |name: &str| RunnerPackages {
        imports: vec![PackageImport {
            from: "src".into(),
            name: name.into(),
            manifest: false,
        }],
        ..RunnerPackages::default()
    };
    let opaque = RunnerPackages {
        builtins: vec!["child_process".into()],
        ..RunnerPackages::default()
    };
    let follows = |tree: &Tree, packages: &RunnerPackages| {
        let deps = installed_dependencies(tree, "").unwrap();
        let mut keys = deps.dependency_keys(Some(&RunnerPackages::default()));
        let segment = keys.of(Some(packages));
        ["lib", "third", "other", "elsewhere"].map(|dir| {
            let file = format!("w/{dir}/src/x.js");
            keys.follows(Some(packages), &segment, &file)
        })
    };
    for (tree, other) in [(npm("w"), "other"), (pnpm(LAYOUT), "user")] {
        let of = |name| follows(&tree, &import(name));
        assert_eq!(of("lib"), [true, true, false, false]);
        assert_eq!(of(other), [true, true, true, false]);
        assert_eq!(of("r"), [false; 4]);
        assert_eq!(follows(&tree, &opaque), [true, true, true, false]);
    }
    // Of these managers a key has the lockfile and no folder.
    assert_eq!(follows(&yarn, &import("lib")), [false; 4]);
}

/// The packages of a workspace beside this worktree, which use one install and
/// each other. Without this the cost of 1,000 is 1,000 times that install.
#[test]
fn folders_that_share_an_install_read_it_once() {
    let mut disk = Tree::default();
    disk.whole = true;
    let mut tree = Tree::default();
    let mut lock = vec![];
    for i in 0..5 {
        disk.file(&format!("w/packages/p{i}/index.js"), "1");
        disk.link(
            &format!("w/node_modules/p{i}"),
            &format!("../packages/p{i}"),
        );
        tree.link(&format!("node_modules/p{i}"), &format!("/w/packages/p{i}"));
        lock.push(format!(
            r#""node_modules/p{i}":{{"resolved":"packages/p{i}","link":true}}"#
        ));
    }
    let lock = format!(r#"{{"packages":{{{}}}}}"#, lock.join(","));
    disk.file(&format!("w/{NPM}"), &lock);
    tree.file(NPM, &lock);
    tree.outside = Some(Box::new(disk));
    let read = |tree: &Tree| {
        let read = tree.outside.as_ref().unwrap().read.take();
        read.iter().filter(|path| path.ends_with(NPM)).count()
    };
    installed_dependencies(&tree, "").unwrap();
    // Also the places where there is none: each package, `packages`, `w`.
    assert_eq!(read(&tree), 5 + 1 + 1);
    // Every one of them uses every other one.
    let all = ["p0", "p1", "p2", "p3", "p4"];
    assert_eq!(moved(&mut tree, all, "packages/p3/index.js"), [true; 5]);
}

#[test]
fn a_link_counts_without_a_graph() {
    let flat = pnpm(r#"{"nodeLinker":"hoisted","virtualStoreDir":".pnpm"}"#);
    let mut stale = pnpm(LAYOUT);
    stale.newer = Some("node_modules/lib".into());
    let mut by_hand = beside(disk("w"));
    by_hand.link("node_modules/lib", "/w/lib");
    by_hand.file(NPM, r#"{"packages":{}}"#);
    for mut tree in [flat, stale, by_hand] {
        let before = keys(&tree, []).0;
        tree.outside.as_mut().unwrap().file("w/third/index.js", "2");
        assert_ne!(keys(&tree, []).0, before);
    }
}

#[test]
fn the_place_of_a_linked_folder_is_in_no_key() {
    let of = |at| keys(&npm(at), ["lib", "other"]);
    assert_eq!(of("w"), of("x/y"));
}

/// The digests are those of the version before this row.
#[test]
fn a_link_in_the_worktree_keeps_the_keys() {
    let mut npm = Tree::default();
    npm.file("packages/a/index.js", "1");
    npm.link("node_modules/a", "../packages/a");
    npm.file(
        NPM,
        r#"{"packages":{
"packages/a":{"version":"1.0.0"},
"node_modules/a":{"resolved":"packages/a","link":true}}}"#,
    );
    let mut pnpm = Tree::default();
    pnpm.file("packages/a/index.js", "1");
    pnpm.link("node_modules/a", "../packages/a");
    pnpm.file("node_modules/.modules.yaml", LAYOUT);
    pnpm.file(
        "node_modules/.pnpm/lock.yaml",
        "lockfileVersion: '9.0'
importers:
  .:
    dependencies:
      a:
        specifier: workspace:*
        version: link:packages/a
",
    );
    for (mut tree, wanted) in [
        (
            npm,
            "335f5a311d02641dbdbd1416677e326efc529fd457cfc4a8bed746dab362300c",
        ),
        (
            pnpm,
            "1a93842f90f7580157b3b1f9076c1b2c939dbe8bc43d125b709d29845999bd0a",
        ),
    ] {
        assert!(installed_dependencies(&tree, "").unwrap().note.is_none());
        let before = keys(&tree, ["a"]);
        assert_eq!(sha256_text(&format!("{before:?}")), wanted);
        tree.file("packages/a/index.js", "2");
        assert_eq!(keys(&tree, ["a"]), before);
    }
}
