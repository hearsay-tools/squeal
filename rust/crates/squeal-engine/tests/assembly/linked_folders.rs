//! 032-613: a dependency that is a link to a folder outside the worktree, as
//! npm leaves it for `file:` and `npm link`, and pnpm for `link:`.
use super::linked_modules::{Clock, node_test, vitest};
use super::*;
use std::{os::unix::fs::symlink, path::Path};

pub(super) fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
pub(super) fn package(at: &Path, name: &str, index: &str) {
    let manifest = format!(r#"{{"name":"{name}","version":"1.0.0","type":"module"}}"#);
    write(&at.join("package.json"), &manifest);
    write(&at.join("index.js"), index);
}
/// npm's record of one package `name` that is a link to the folder beside.
pub(super) fn npm(at: &Path, name: &str) {
    let lock = format!(
        r#"{{"packages":{{"../{name}":{{"version":"1.0.0"}},"node_modules/{name}":{{"resolved":"../{name}","link":true}}}}}}"#
    );
    symlink_in(at, name);
    // Last, as npm does: a lock older than a package is not believed.
    write(&at.join("node_modules/.package-lock.json"), &lock);
}
fn pnpm(at: &Path, name: &str) {
    symlink_in(at, name);
    let layout = r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#;
    write(&at.join("node_modules/.modules.yaml"), layout);
    let lock = format!(
        "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      {name}:\n        specifier: link:../{name}\n        version: link:../{name}\n"
    );
    write(&at.join("node_modules/.pnpm/lock.yaml"), &lock);
}
fn symlink_in(at: &Path, name: &str) {
    let modules = at.join("node_modules");
    fs::create_dir_all(&modules).unwrap();
    symlink(format!("../../{name}"), modules.join(name)).unwrap();
}

/// The test imports `dep`, which imports `used` from its own install, which
/// is a link to `third`.
fn follows(t: &Scratch, install: fn(&Path, &str)) {
    let repo = t.0.join("repo");
    let dep = t.0.join("dep");
    let used = "export {default} from 'used';";
    package(&dep, "dep", used);
    package(&t.0.join("used"), "used", "export default 1;");
    install(&dep, "used");
    install(&repo, "dep");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut clock = Clock::new();
    clock.ends(&mut e, &Outcome::Pass);
    // Nothing of it changed: the next look keeps the results and the session.
    let (host, key) = (e.status().hosts[0], e.status().files[0].key.clone());
    write(&dep.join(".git/index"), "a commit");
    write(&dep.join("node_modules/.cache/x"), "a cache");
    clock.pass();
    for _ in 0..50 {
        pump(&mut e, clock.now());
        std::thread::sleep(Duration::from_millis(4));
    }
    clock.ends(&mut e, &Outcome::Pass);
    assert_eq!(
        (e.status().hosts[0], &e.status().files[0].key),
        (host, &key)
    );
    for (path, wrong, right) in [
        ("dep/index.js", "export default 2;", used),
        ("used/index.js", "export default 2;", "export default 1;"),
    ] {
        for (text, wanted) in [(wrong, Outcome::Fail), (right, Outcome::Pass)] {
            write(&t.0.join(path), text);
            clock.pass();
            clock.ends(&mut e, &wanted);
        }
        assert_eq!(e.status().files[0].key, key, "{path}");
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn node_tests_follow_a_folder_that_npm_links() {
    follows(&node_test("folder-npm-node"), npm);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn node_tests_follow_a_folder_that_pnpm_links() {
    follows(&node_test("folder-pnpm-node"), pnpm);
}

pub(super) fn with_vitest(name: &str) -> Scratch {
    let t = vitest(name);
    let modules = t.0.join("repo/node_modules");
    fs::create_dir_all(&modules).unwrap();
    // Beside the repository, where Node finds it for `repo` as well.
    let real = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest");
    fs::create_dir_all(t.0.join("node_modules")).unwrap();
    symlink(real, t.0.join("node_modules/vitest")).unwrap();
    t
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_follows_a_folder_that_npm_links() {
    follows(&with_vitest("folder-npm-vitest"), npm);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_follows_a_folder_that_pnpm_links() {
    follows(&with_vitest("folder-pnpm-vitest"), pnpm);
}
