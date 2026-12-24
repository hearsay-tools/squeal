//! 032-611: a dependency on a folder of this disk. pnpm copies or hard-links
//! its files, and its lockfile stays the same whatever is in them.
use super::*;
use std::os::unix::fs::symlink;

const INNER: &str = "node_modules/.pnpm/inner@file+..+inner/node_modules/inner";
const OUTER: &str = "node_modules/.pnpm/outer@file+..+outer/node_modules";

fn setup(name: &str, import: &str) -> Scratch {
    let t = Scratch::new(name);
    t.write(".gitignore", "node_modules\n");
    t.write("a.test.mjs", &format!("import test from 'node:test';import n from '{import}';test('works',()=>{{if(n!==1)throw Error('wrong')}})"));
    t
}
fn file(t: &Scratch, path: &str, text: &str) {
    fs::create_dir_all(t.0.join("repo").join(path).parent().unwrap()).unwrap();
    t.write(path, text);
}
fn link(t: &Scratch, target: &str, path: &str) {
    let path = t.0.join("repo").join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    symlink(target, path).unwrap();
}
fn package(t: &Scratch, at: &str, name: &str, index: &str) {
    let manifest =
        format!(r#"{{"name":"{name}","version":"1.0.0","type":"module","exports":"./index.js"}}"#);
    file(t, &format!("{at}/package.json"), &manifest);
    file(t, &format!("{at}/index.js"), index);
}
/// The records that pnpm writes last, with the same bytes at every install.
fn record(t: &Scratch, importers: &str, rest: &str) {
    let layout = r#"{"nodeLinker":"isolated","virtualStoreDir":".pnpm"}"#;
    file(t, "node_modules/.modules.yaml", layout);
    let lock =
        format!("lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n{importers}{rest}");
    file(t, "node_modules/.pnpm/lock.yaml", &lock);
}
fn copied(t: &Scratch) {
    record(
        t,
        "      outer:\n        specifier: file:../outer\n        version: file:../outer\n",
        "packages:
  inner@file:../inner:
    resolution: {directory: ../inner, type: directory}
  outer@file:../outer:
    resolution: {directory: ../outer, type: directory}
snapshots:
  inner@file:../inner: {}
  outer@file:../outer:
    dependencies:
      inner: file:../inner
",
    );
}

struct Clock(Instant, u64);
impl Clock {
    /// To the next look at the whole worktree, which ignored files need.
    fn look(&mut self) {
        self.1 += 31_000;
    }
    #[track_caller]
    fn ends(&self, e: &mut WorktreeEngine, wanted: &Outcome) {
        let start = Instant::now();
        until(|| {
            pump(e, self.0.elapsed().as_millis() as u64 + self.1);
            let c = e.control();
            let status = e.status();
            let ended = c.ready
                && !c.running
                && status.files.len() == 1
                && status.files[0].current
                && (status.files[0].known.as_ref()).is_some_and(|k| k.states[0].outcome == *wanted);
            let left = start.elapsed() < Duration::from_secs(11);
            assert!(ended || left, "{:?}", e.status());
            ended
        });
    }
}
fn start(t: &Scratch) -> (WorktreeEngine, Clock) {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let clock = Clock(Instant::now(), 0);
    clock.ends(&mut e, &Outcome::Pass);
    (e, clock)
}

/// `outer`, which imports `inner`. Both came from a folder.
fn nested(t: &Scratch) {
    package(t, INNER, "inner", "export default 1;");
    package(
        t,
        &format!("{OUTER}/outer"),
        "outer",
        "export {default} from 'inner';",
    );
    link(
        t,
        "../../inner@file+..+inner/node_modules/inner",
        &format!("{OUTER}/inner"),
    );
    link(
        t,
        ".pnpm/outer@file+..+outer/node_modules/outer",
        "node_modules/outer",
    );
    copied(t);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_nested_folder_package_changes_below_the_same_lockfile() {
    let t = setup("folder", "outer");
    nested(&t);
    // As pnpm does it by default: one file with two names.
    let source = t.0.join("inner.js");
    let index = t.0.join("repo").join(INNER).join("index.js");
    fs::hard_link(&index, &source).unwrap();
    let (mut e, mut clock) = start(&t);
    let (host, key) = (e.status().hosts[0], e.status().files[0].key.clone());

    // An install that changes nothing keeps the result and the session.
    copied(&t);
    clock.look();
    for _ in 0..50 {
        pump(&mut e, clock.0.elapsed().as_millis() as u64 + clock.1);
        std::thread::sleep(Duration::from_millis(4));
    }
    assert_eq!(
        (e.status().hosts[0], &e.status().files[0].key),
        (host, &key)
    );
    clock.ends(&mut e, &Outcome::Pass);

    // An edit in the folder itself. No install, and no time of a folder moves.
    fs::write(&source, "export default 2;").unwrap();
    clock.look();
    clock.ends(&mut e, &Outcome::Fail);
    fs::write(&source, "export default 1;").unwrap();
    clock.look();
    clock.ends(&mut e, &Outcome::Pass);
    assert_eq!(e.status().files[0].key, key);

    // An install that puts another file there.
    let new = index.with_extension("tmp");
    let folder = index.parent().unwrap();
    let before = fs::metadata(folder).unwrap().modified().unwrap();
    fs::write(&new, "export default 3;").unwrap();
    fs::rename(&new, &index).unwrap();
    fs::File::open(folder)
        .unwrap()
        .set_modified(before)
        .unwrap();
    copied(&t);
    clock.look();
    clock.ends(&mut e, &Outcome::Fail);
    e.shutdown().unwrap();
}

/// The review of 032-603: two worktrees, and one's packages are a link to the
/// other's.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_folder_package_changes_in_every_worktree_that_shares_the_install() {
    let (one, two) = (setup("one", "outer"), setup("two", "outer"));
    nested(&one);
    let shared = one.0.join("repo/node_modules");
    symlink(&shared, two.0.join("repo/node_modules")).unwrap();
    let mut worktrees = [start(&one), start(&two)];
    for (value, wanted) in [(2, Outcome::Fail), (1, Outcome::Pass)] {
        // As `pnpm install` in the first worktree leaves it.
        one.write(
            &format!("{INNER}/index.js"),
            &format!("export default {value};"),
        );
        copied(&one);
        for (e, clock) in &mut worktrees {
            clock.look();
            clock.ends(e, &wanted);
        }
    }
    for (e, _) in worktrees {
        e.shutdown().unwrap();
    }
}

/// A linked folder of this worktree is a source like any other: it needs no
/// install and no look at the whole worktree.
fn linked(name: &str, importers: &str) {
    let t = setup(name, "outer");
    package(&t, "packages/outer", "outer", "export default 1;");
    link(&t, "../packages/outer", "node_modules/outer");
    record(
        &t,
        "      outer:\n        specifier: x\n        version: link:packages/outer\n",
        importers,
    );
    let (mut e, clock) = start(&t);
    t.write("packages/outer/index.js", "export default 2;");
    clock.ends(&mut e, &Outcome::Fail);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_link_dependency_is_followed_as_a_source() {
    linked("link", "");
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_workspace_package_is_followed_as_a_source() {
    linked("workspace", "  packages/outer: {}\n");
}
