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

fn local(t: &Scratch, recursive: bool) -> WorktreeEngine {
    seeded(t, recursive, Seed::default())
}

/// Each folder of `project`, listed one by one: the first run that lists them
/// all at once finds them in its key (032-1220).
pub(super) fn held() -> Seed {
    let dirs = array![
        "data",
        "data/cache",
        "data/cache/deep",
        "data/empty",
        "data/nest",
        "data/nest/in",
        "data/sub",
        "data/sub/deep"
    ];
    Seed {
        observed: Some(
            object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>dirs}]},
        ),
        ..Seed::default()
    }
}

fn seeded(t: &Scratch, recursive: bool, seed: Seed) -> WorktreeEngine {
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
    /// The folder goes and comes again, with the same names.
    Remade,
}
impl Edit {
    fn make(self, dir: &std::path::Path) {
        match self {
            Self::Added | Self::Reverted => fs::write(dir.join("new.txt"), "x").unwrap(),
            Self::Directory => fs::create_dir(dir.join("new")).unwrap(),
            Self::Ignored => fs::write(dir.join("new.out"), "x").unwrap(),
            Self::Link => std::os::unix::fs::symlink("nowhere", dir.join("new")).unwrap(),
            Self::Remade => {
                let away = dir.with_extension("away");
                fs::rename(dir, &away).unwrap();
                fs::create_dir(dir).unwrap();
                for entry in fs::read_dir(&away).unwrap() {
                    let name = entry.unwrap().file_name();
                    fs::rename(away.join(&name), dir.join(&name)).unwrap();
                }
                fs::remove_dir(away).unwrap();
            }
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

/// Change a listed directory while the second run, whose key already holds
/// it, is open. The watch clock stands still and nothing steps the engine
/// meanwhile, so only the pass at the end of the run can see the change.
pub(super) fn refuses(t: &Scratch, mut e: WorktreeEngine, dir: &str, edit: Edit) {
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Stale);
    let _ = fs::remove_file(t.0.join("entered"));
    fs::write(t.0.join("gate"), "").unwrap();
    refuses_this(t, e, dir, edit);
}

/// As `refuses`, for the run that starts next. The file `gate` is there.
pub(super) fn refuses_this(t: &Scratch, mut e: WorktreeEngine, dir: &str, edit: Edit) {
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
    let reverted = matches!(edit, Edit::Reverted | Edit::Remade);
    assert_eq!(status.files[0].key == key, reverted);
    // Neither an empty directory nor an ignored file is a revision.
    let numbered = matches!(edit, Edit::Added | Edit::Link);
    assert_eq!(status.revision != revision, numbered);
    // The retry read what the key holds now.
    let retry = result(&mut e, 0);
    assert_eq!(
        retry.files[0].decision,
        Decision::Accepted,
        "{dir} {edit:?} {retry:?}"
    );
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

/// The first run may teach the key its listings. The next one must be kept.
pub(super) fn saves(mut e: WorktreeEngine, remote: Option<&str>) {
    let seen = decisions(&mut e);
    assert_eq!(seen, [Decision::Stale, Decision::Accepted]);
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
    saves(local(&t, false), None);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn local_recursive_listing_is_saved() {
    let t = Scratch::new("recursive");
    saves(local(&t, true), None);
}

/// Changes during a first recursive run that `refuses_this` has to refuse.
pub(super) fn during() -> impl Iterator<Item = (&'static str, Edit)> {
    let remade = ["data", "data/empty", "data/nest", "data/sub/deep"];
    let moved = [Edit::Added, Edit::Reverted].map(|edit| ("data", edit));
    let remade = remade.map(|dir| (dir, Edit::Remade));
    UNNAMED.into_iter().chain(moved).chain(remade)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_local_first_walk_of_held_folders_is_saved_at_once() {
    let t = Scratch::new("first-walk");
    let mut e = seeded(&t, true, held());
    assert_eq!(decisions(&mut e), [Decision::Accepted]);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_during_a_local_first_walk_is_refused() {
    for (dir, edit) in during() {
        let t = Scratch::new("first-walk-moved");
        fs::write(t.0.join("gate"), "").unwrap();
        refuses_this(&t, seeded(&t, true, held()), dir, edit);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn local_listing_moved_during_a_quiet_run_is_refused() {
    for edit in [Edit::Added, Edit::Reverted] {
        for (recursive, dir) in [(false, "data"), (true, "data"), (true, "data/sub/deep")] {
            let t = Scratch::new("moved");
            refuses(&t, local(&t, recursive), dir, edit);
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_in_an_unnamed_directory_during_a_quiet_run_is_refused() {
    for (dir, edit) in UNNAMED {
        let t = Scratch::new("unnamed");
        refuses(&t, local(&t, true), dir, edit);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_in_an_unnamed_directory_while_idle_is_not_current() {
    let t = Scratch::new("idle");
    let mut e = local(&t, true);
    assert_eq!(decisions(&mut e), [Decision::Stale, Decision::Accepted]);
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
/// is refused, and the file rests instead of running without end.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_tree_with_a_link_to_a_directory_rests_after_three_runs() {
    let t = Scratch::new("linked");
    let mut e = local(&t, true);
    let link = t.0.join("repo/data/link");
    std::os::unix::fs::symlink("sub", &link).unwrap();
    // The first run teaches the key its listings. It counts too.
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Stale);
    for _ in 0..2 {
        assert_eq!(result(&mut e, 0).files[0].decision, Decision::Unstable);
    }
    rests(&mut e);
    // Neither an unrelated edit nor another scan starts it again.
    t.write("other.txt", "x");
    e.reconcile();
    rests(&mut e);
    // The edit that makes the tree whole again does.
    fs::remove_file(link).unwrap();
    e.reconcile();
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

fn rests(e: &mut WorktreeEngine) {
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
    let mut e = local(&t, true);
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Stale);
    let _ = fs::remove_file(t.0.join("entered"));
    fs::write(t.0.join("gate"), "").unwrap();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        t.0.join("entered").exists()
    });
    let key = e.status().files[0].key.clone();
    fs::create_dir(t.0.join("repo/data/empty/new")).unwrap();
    fs::remove_file(t.0.join("gate")).unwrap();
    e.shutdown().unwrap();
    let seed = Seed {
        observed: Some(
            object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>array!["data"],"recursive"=>array!["data"]}]},
        ),
        ..Seed::default()
    };
    let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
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
    saves(e, Some("container backend"));
}
