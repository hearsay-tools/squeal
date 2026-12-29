//! 032-603: a worktree whose packages are a link to a folder outside it.
use super::*;
use std::{os::unix::fs::symlink, path::Path};

const NODE: &str = r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#;
const VITEST: &str =
    r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#;
const TEST: &str = "import test from 'node:test';import n from 'dep';test('works',()=>{if(n!==1)throw Error('wrong')})";

fn shared(t: &Scratch) -> PathBuf {
    t.0.join("shared/node_modules")
}
fn modules(t: &Scratch) -> PathBuf {
    t.0.join("repo/node_modules")
}
/// What an install of version `n` leaves behind.
fn install(at: &Path, n: u8) {
    let dep = at.join("dep");
    fs::create_dir_all(&dep).unwrap();
    let write = |path: PathBuf, text: String| fs::write(path, text).unwrap();
    write(dep.join("index.js"), format!("export default {n};"));
    write(
        dep.join("package.json"),
        format!(r#"{{"name":"dep","version":"{n}.0.0","type":"module"}}"#),
    );
    write(
        at.join(".package-lock.json"),
        format!(r#"{{"packages":{{"node_modules/dep":{{"version":"{n}.0.0"}}}}}}"#),
    );
}
pub(super) fn node_test(name: &str) -> Scratch {
    let t = Scratch::new(name);
    t.write("squeal.config.json", NODE);
    t.write(".gitignore", "node_modules\n");
    t.write("a.test.mjs", TEST);
    t
}
pub(super) fn vitest(name: &str) -> Scratch {
    let t = Scratch::new(name);
    t.write("squeal.config.json", VITEST);
    t.write(".gitignore", "node_modules\n");
    t.write("package.json", r#"{"type":"module"}"#);
    t.write(
        "vitest.config.mjs",
        "export default {test:{include:['*.spec.mjs']}};",
    );
    t.write(
        "a.spec.mjs",
        "import {expect,it} from 'vitest';import n from 'dep';it('v',()=>expect(n).toBe(1));",
    );
    t
}
/// The last outcome when every listed file has a current result.
pub(super) fn outcome(e: &WorktreeEngine) -> Option<Outcome> {
    let c = e.control();
    let status = e.status();
    let [file] = status.files.as_slice() else {
        return None;
    };
    let known = file.known.as_ref()?;
    (c.ready && !c.running && file.current).then(|| known.states[0].outcome)
}
pub(super) struct Clock(pub(super) Instant, pub(super) u64);
impl Clock {
    pub(super) fn new() -> Self {
        Self(Instant::now(), 0)
    }
    pub(super) fn now(&self) -> u64 {
        self.0.elapsed().as_millis() as u64 + self.1
    }
    /// To the next look at the whole worktree, which git-ignored files need.
    pub(super) fn pass(&mut self) {
        self.1 += 31_000;
    }
    #[track_caller]
    pub(super) fn ends(&self, e: &mut WorktreeEngine, wanted: &Outcome) {
        let start = Instant::now();
        until(|| {
            pump(e, self.now());
            let ended = outcome(e).as_ref() == Some(wanted);
            let left = start.elapsed() < Duration::from_secs(11);
            assert!(ended || left, "{:?}", e.status());
            ended
        });
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn node_tests_run_and_an_install_in_the_linked_folder_is_news() {
    let t = node_test("linked-node");
    install(&shared(&t), 1);
    symlink(shared(&t), modules(&t)).unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut clock = Clock::new();
    clock.ends(&mut e, &Outcome::Pass);
    assert!(e.failed_runners().is_empty());
    // Nothing moved: a whole look keeps the results and the session.
    let (host, key) = (e.status().hosts[0], e.status().files[0].key.clone());
    clock.pass();
    for _ in 0..50 {
        pump(&mut e, clock.now());
        std::thread::sleep(Duration::from_millis(4));
    }
    assert_eq!(outcome(&e), Some(Outcome::Pass));
    assert_eq!(
        (e.status().hosts[0], &e.status().files[0].key),
        (host, &key)
    );
    install(&shared(&t), 2);
    clock.pass();
    clock.ends(&mut e, &Outcome::Fail);
    // Other packages, now in a folder of the worktree itself, and back.
    fs::remove_file(modules(&t)).unwrap();
    install(&modules(&t), 1);
    clock.pass();
    clock.ends(&mut e, &Outcome::Pass);
    assert_eq!(e.status().files[0].key, key);
    fs::remove_dir_all(modules(&t)).unwrap();
    symlink("../shared/node_modules", modules(&t)).unwrap();
    clock.pass();
    clock.ends(&mut e, &Outcome::Fail);
    // A link to another folder of the same worktree.
    install(&t.0.join("repo/own/node_modules"), 1);
    fs::remove_file(modules(&t)).unwrap();
    symlink("own/node_modules", modules(&t)).unwrap();
    clock.pass();
    clock.ends(&mut e, &Outcome::Pass);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn vitest_runs_from_a_linked_folder() {
    let t = vitest("linked-vitest");
    install(&shared(&t), 1);
    let real = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest");
    symlink(real, shared(&t).join("vitest")).unwrap();
    symlink(shared(&t), modules(&t)).unwrap();
    let names = || {
        let mut names: Vec<_> = fs::read_dir(shared(&t))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            // Vite's own cache, as in a run without Squeal.
            .filter(|name| !name.starts_with(".vite"))
            .collect();
        names.sort();
        names
    };
    let before = names();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let mut clock = Clock::new();
    clock.ends(&mut e, &Outcome::Pass);
    assert_eq!(names(), before);
    install(&shared(&t), 2);
    clock.pass();
    clock.ends(&mut e, &Outcome::Fail);
    e.shutdown().unwrap();
}

/// How many discoveries failed in the next 100 s of the engine's clock, which
/// runs at 20 times ours here, and what it shows then. A busy machine gets
/// longer for the third. The pauses 1, 1, 2, 4, 8, 16, 30 and 30 s leave room
/// for nine where a try takes no time.
fn failures(e: &mut WorktreeEngine, from: u64) -> (u64, u64) {
    let (first, at) = (e.listing_failures(), Instant::now());
    let mut now = from;
    let few = |e: &WorktreeEngine| e.listing_failures() - first < 3;
    while now < from + 100_000 || few(e) && at.elapsed() < Duration::from_secs(30) {
        now = from + at.elapsed().as_millis() as u64 * 20;
        pump(e, now);
        std::thread::sleep(Duration::from_millis(2));
    }
    (e.listing_failures() - first, now)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_link_that_leads_nowhere_is_named_and_not_tried_for_ever() {
    let t = vitest("nowhere");
    symlink("/no/such/folder", modules(&t)).unwrap();
    // This scratch is inside the repository, whose Vitest it would find.
    let stub = t.0.join("node_modules/vitest");
    fs::create_dir_all(&stub).unwrap();
    let package = r#"{"name":"vitest","version":"0.0.0","exports":{}}"#;
    fs::write(stub.join("package.json"), package).unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let (count, _) = failures(&mut e, 0);
    assert!((3..=9).contains(&count), "{count}, {:?}", e.status());
    let failed = e.failed_runners();
    let expected = "the packages of this worktree cannot be read: node_modules is a link to /no/such/folder, which is not there";
    assert_eq!(failed[0].reason, expected, "{failed:?}");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn packages_that_cannot_be_read_are_named_until_they_can() {
    let t = node_test("unreadable");
    symlink("node_modules", modules(&t)).unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let (count, now) = failures(&mut e, 0);
    assert!((3..=9).contains(&count), "{count}, {:?}", e.status());
    let why = e.failed_runners()[0].reason.clone();
    assert!(
        why.starts_with("the packages of this worktree cannot be read: "),
        "{why}"
    );
    assert!(why.contains("node_modules"), "{why}");
    // A command that asks does not wait for the long pause.
    fs::remove_file(modules(&t)).unwrap();
    install(&modules(&t), 1);
    e.retry_failed();
    let at = Instant::now();
    until(|| {
        pump(&mut e, now + 1_000 + at.elapsed().as_millis() as u64);
        outcome(&e) == Some(Outcome::Pass)
    });
    assert!(e.failed_runners().is_empty());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_ends_the_long_pause() {
    let t = node_test("edit-ends");
    install(&modules(&t), 1);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let clock = Clock::new();
    clock.ends(&mut e, &Outcome::Pass);
    // A real I/O error, not a syntax error with a working fallback.
    let config = t.0.join("repo/squeal.config.json");
    fs::remove_file(&config).unwrap();
    fs::create_dir(&config).unwrap();
    // The edit itself is one try.
    let (count, end) = failures(&mut e, clock.now());
    assert!((3..=10).contains(&count), "{count}, {:?}", e.status());
    fs::remove_dir(&config).unwrap();
    t.write("squeal.config.json", NODE);
    let at = Instant::now();
    until(|| {
        // Far less than the pause between two tries by now.
        let now = end + at.elapsed().as_millis() as u64;
        assert!(now < end + 8_000, "{:?}", e.status());
        pump(&mut e, now);
        outcome(&e) == Some(Outcome::Pass)
    });
    e.shutdown().unwrap();
}
