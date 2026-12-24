//! 032-523. A run that lists directories saves its result once the selected
//! key holds every listing it read, on this machine and on a guest.
use super::*;

const LISTS: &str = r#"import {it} from 'vitest';import fs from 'node:fs';
it('lists',{timeout:30000},async()=>{const names=fs.readdirSync('data',{recursive:RECURSIVE});
fs.writeFileSync('../entered','');
while(fs.existsSync('../gate'))await new Promise(r=>setTimeout(r,10));
if(!names.includes('sub'))throw Error(names.join())});"#;

pub(super) fn project(t: &Scratch) {
    t.write("squeal.config.json", r#"{"inputs":["data/**"],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    fs::create_dir_all(t.0.join("repo/data/sub/deep")).unwrap();
    t.write("data/one.txt", "1");
    t.write("data/sub/deep/two.txt", "2");
    // No ledger file names any of these (032-530).
    fs::create_dir_all(t.0.join("repo/data/empty")).unwrap();
    fs::create_dir_all(t.0.join("repo/data/nest/in")).unwrap();
    fs::create_dir_all(t.0.join("repo/data/cache/deep")).unwrap();
    t.write("data/cache/deep/kept.out", "ignored");
    fs::create_dir_all(t.0.join("repo/.git/info")).unwrap();
    t.write(".git/info/exclude", "*.out\n");
}

/// The first key has what an earlier run listed.
fn seen(recursive: bool) -> Seed {
    let deep = if recursive { array!["data"] } else { array![] };
    Seed {
        observed: Some(
            object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>array!["data"],"recursive"=>deep}]},
        ),
        ..Seed::default()
    }
}

fn local(t: &Scratch, recursive: bool) -> WorktreeEngine {
    local_from(t, recursive, Seed::default())
}
fn knowing(t: &Scratch, recursive: bool) -> WorktreeEngine {
    local_from(t, recursive, seen(recursive))
}
fn local_from(t: &Scratch, recursive: bool, seed: Seed) -> WorktreeEngine {
    project(t);
    t.write(".gitignore", "node_modules/\n");
    fs::create_dir(t.0.join("repo/node_modules")).unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        t.0.join("repo/node_modules/vitest"),
    )
    .unwrap();
    t.write("package.json", r#"{"type":"module"}"#);
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['a.test.mjs']}};",
    );
    t.write(
        "a.test.mjs",
        &LISTS.replace("RECURSIVE", &recursive.to_string()),
    );
    WorktreeEngine::start(t.reg(), seed, 0).unwrap()
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Edit {
    Added,
    Reverted,
    Directory,
    Ignored,
    Link,
}
impl Edit {
    fn make(self, dir: &std::path::Path) {
        match self {
            Self::Added | Self::Reverted => fs::write(dir.join("new.txt"), "x").unwrap(),
            Self::Directory => fs::create_dir(dir.join("new")).unwrap(),
            Self::Ignored => fs::write(dir.join("new.out"), "x").unwrap(),
            Self::Link => std::os::unix::fs::symlink("nowhere", dir.join("new")).unwrap(),
        }
        if matches!(self, Self::Reverted) {
            fs::remove_file(dir.join("new.txt")).unwrap();
        }
    }
}
/// Each kind of entry, in directories no ledger file names.
pub(super) const UNNAMED: [(&str, Edit); 7] = [
    ("data/empty", Edit::Added),
    ("data/empty", Edit::Reverted),
    ("data/empty", Edit::Directory),
    ("data/empty", Edit::Ignored),
    ("data/empty", Edit::Link),
    ("data/nest/in", Edit::Directory),
    ("data/cache/deep", Edit::Ignored),
];

/// The same with the second run, whose key already holds the directory.
pub(super) fn refuses(t: &Scratch, mut e: WorktreeEngine, dir: &str, edit: Edit) {
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Stale);
    let _ = fs::remove_file(t.0.join("entered"));
    refuses_next(t, e, dir, edit, true);
}

/// Change a listed directory while a run is open. The watch clock stands still
/// and nothing steps the engine meanwhile, so only the pass at the end of the
/// run can see the change. `held`: the key it was selected with has the directory.
fn refuses_next(t: &Scratch, mut e: WorktreeEngine, dir: &str, edit: Edit, held: bool) {
    fs::write(t.0.join("gate"), "").unwrap();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        t.0.join("entered").exists()
    });
    let key = e.status().files[0].key.clone();
    let revision = e.status().revision;
    edit.make(&t.0.join("repo").join(dir));
    fs::remove_file(t.0.join("gate")).unwrap();
    let batch = result(&mut e, 0);
    assert_eq!(batch.end, End::Completed);
    assert_eq!(batch.files[0].decision, Decision::Stale, "{dir} {edit:?}");
    assert!(batch.files[0].states.is_empty());
    let status = e.status();
    assert!(!status.files[0].current && status.files[0].known.is_none());
    let reverted = matches!(edit, Edit::Reverted);
    assert_eq!(status.files[0].key == key, reverted && held);
    // Neither an empty directory nor an ignored file is a revision.
    let numbered = matches!(edit, Edit::Added | Edit::Link);
    assert_eq!(status.revision != revision, numbered);
    // The retry read what the key holds now.
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

/// Every decision up to the saved one, or to the third discard, after which
/// the scheduler never offers the file again.
fn decisions(e: &mut WorktreeEngine) -> Vec<Decision> {
    let mut seen = vec![];
    while seen.len() < 3 && seen.last() != Some(&Decision::Accepted) {
        seen.push(result(e, 0).files[0].decision);
    }
    seen
}

/// The first run teaches the key its listings, and the next one is kept.
pub(super) fn saves(e: WorktreeEngine, remote: Option<&str>) {
    saves_after(e, remote, &[Decision::Stale, Decision::Accepted]);
}

/// On this disk nothing moved since the launch, so the first is (032-566).
fn saves_first(e: WorktreeEngine, remote: Option<&str>) {
    saves_after(e, remote, &[Decision::Accepted]);
}

fn saves_after(mut e: WorktreeEngine, remote: Option<&str>, expected: &[Decision]) {
    assert_eq!(decisions(&mut e), expected);
    let file = &e.status().files[0];
    assert!(file.current);
    let known = file.known.as_ref().unwrap();
    assert_eq!(known.remote.as_deref(), remote);
    assert_eq!(known.states[0].outcome, Outcome::Pass);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn local_flat_listing_is_saved() {
    let t = Scratch::new("flat");
    saves_first(local(&t, false), None);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn local_recursive_listing_is_saved() {
    let t = Scratch::new("recursive");
    saves_first(local(&t, true), None);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn local_listing_moved_during_a_quiet_run_is_refused() {
    for edit in [Edit::Added, Edit::Reverted] {
        for (recursive, dir) in [(false, "data"), (true, "data"), (true, "data/sub/deep")] {
            let t = Scratch::new("moved");
            refuses_next(&t, local(&t, recursive), dir, edit, false);
            let t = Scratch::new("moved-held");
            refuses_next(&t, knowing(&t, recursive), dir, edit, true);
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_in_an_unnamed_directory_during_a_quiet_run_is_refused() {
    for (dir, edit) in UNNAMED {
        let t = Scratch::new("unnamed");
        refuses_next(&t, local(&t, true), dir, edit, false);
        let t = Scratch::new("unnamed-held");
        refuses_next(&t, knowing(&t, true), dir, edit, true);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_in_an_unnamed_directory_while_idle_is_not_current() {
    let t = Scratch::new("idle");
    let mut e = local(&t, true);
    assert_eq!(decisions(&mut e), [Decision::Accepted]);
    for (n, (dir, edit)) in UNNAMED.into_iter().enumerate() {
        let before = e.status();
        assert!(before.files[0].current && !before.running);
        let dir = t.0.join("repo").join(dir).join(format!("step{n}"));
        // Alternate between the parent and what was made in it.
        fs::create_dir(&dir).unwrap();
        let confirmed = e.confirm_inputs(1000).unwrap();
        assert!(!(confirmed && e.status().files[0].current), "{dir:?}");
        assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
        assert_ne!(e.status().files[0].key, before.files[0].key);
        edit.make(&dir);
        let confirmed = e.confirm_inputs(1000).unwrap();
        assert!(!(confirmed && e.status().files[0].current), "{dir:?}");
        until(|| {
            pump(&mut e, 0);
            e.status().files.first().is_some_and(|f| f.current)
        });
    }
    e.shutdown().unwrap();
}

/// Node lists through a link to a directory, the engine does not. The result
/// is refused, and the file is given up instead of running without end.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_tree_with_a_link_to_a_directory_is_given_up_after_three_runs() {
    let t = Scratch::new("linked");
    let mut e = local(&t, true);
    let link = t.0.join("repo/data/link");
    std::os::unix::fs::symlink("sub", &link).unwrap();
    // The first run teaches the key its listings. The scheduler counts from
    // the key it then has.
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Stale);
    assert_eq!(decisions(&mut e), [Decision::Unstable; 3]);
    given_up(&mut e);
    // Neither an unrelated edit nor another scan starts it again.
    t.write("other.txt", "x");
    e.reconcile();
    given_up(&mut e);
    // The edit that makes the tree whole again does.
    fs::remove_file(link).unwrap();
    e.reconcile();
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

fn given_up(e: &mut WorktreeEngine) {
    let end = Instant::now() + Duration::from_secs(1);
    while Instant::now() < end {
        assert!(pump(e, 0).is_none(), "ran again");
        std::thread::sleep(Duration::from_millis(4));
    }
    let status = e.status();
    assert!(status.ready && !status.running && !status.files[0].current);
    assert_eq!(status.files[0].phase, Some(Phase::Unknown));
}

/// The run is lost with the engine. Its successor keys the disk it finds.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_restart_during_the_run_keeps_nothing_of_it() {
    let t = Scratch::new("restart");
    let mut e = knowing(&t, true);
    fs::write(t.0.join("gate"), "").unwrap();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        t.0.join("entered").exists()
    });
    let key = e.status().files[0].key.clone();
    fs::create_dir(t.0.join("repo/data/empty/new")).unwrap();
    fs::remove_file(t.0.join("gate")).unwrap();
    e.shutdown().unwrap();
    let mut e = WorktreeEngine::start(t.reg(), seen(true), 0).unwrap();
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    assert_ne!(e.status().files[0].key, key);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn container_listing_is_saved() {
    let t = Scratch::new("container");
    let reg = container::docker(&t);
    project(&t);
    t.write("squeal.config.json", r#"{"jest":[{"name":"kit","config":"jest.config.js","container":"backend"}],"containers":{"backend":{"image":"demo","keyMode":"image-id"}},"inputs":["data/**"],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write(".gitignore", "node_modules/\n");
    let jest = cancel::fixture(
        &t,
        "import {installJest} from './test/helpers/jest-env.ts'; console.log(installJest(30));",
    );
    cancel::link(&t, "jest", PathBuf::from(jest).join("node_modules/jest"));
    t.write("package.json", r#"{"name":"kit","private":true}"#);
    t.write(
        "jest.config.js",
        "module.exports={testEnvironment:'node',testMatch:['<rootDir>/a.test.js']};",
    );
    t.write("a.test.js", "test('lists',()=>{const names=require('fs').readdirSync('data',{recursive:true});if(!names.includes('sub'))throw Error(names.join())});");
    container::allow(&t, true);
    let js = t.reg();
    let bin = js.env.session_node().unwrap().parent().unwrap();
    fs::write(t.0.join("js"), format!("{}\n", bin.display())).unwrap();
    let e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    saves_first(e, Some("container backend"));
}
