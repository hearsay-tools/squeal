//! 032-1220. Another worktree tells which names a run asked for. One that is
//! nowhere here moves no key, so the published keys stand: no look at the
//! worktree, no listing and no plan, but the name is an input from then on.
use super::*;
use squeal_engine::keying::{ClosureList, Index};
use std::{collections::BTreeSet, os::unix::fs::symlink};
#[path = "nowhere/git.rs"]
mod git;
#[path = "nowhere/random.rs"]
mod random;

type Names = BTreeSet<String>;

/// It asks no store and runs nothing by itself. All of `made` is there.
fn worktree(name: &str, body: &str) -> Scratch {
    let t = Scratch::new(name);
    scratch::project(
        &t,
        ".tmp/\nmade/\n*.log\n",
        &["src/one", "src/two"],
        &[".tmp/a/here", ".tmp/b/here", ".tmp/b/none"],
        body,
    );
    symlink("a", t.0.join("repo/.tmp/link")).unwrap();
    symlink("src", t.0.join("repo/out")).unwrap();
    t.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
    );
    t
}

/// The same with `node:test`, which tells every read as a load. No link yet.
fn loads(name: &str) -> Scratch {
    let t = worktree(name, "");
    fs::remove_file(t.0.join("repo/out")).unwrap();
    fs::remove_file(t.0.join("repo/vitest.config.mjs")).unwrap();
    t.write(
        "a.test.mjs",
        "import test from 'node:test';test('works',()=>{});",
    );
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-only"},
        "runtimeFiles":[{"project":"app","tests":["a.test.mjs"],"paths":["src/m"]}],"coverage":{"enabled":false}}"#,
    );
    t
}

fn evidence(e: &WorktreeEngine, paths: &[&str], folders: &[&str]) -> squeal_json::Value {
    let f = &e.status().files[0].file;
    let list = |names: &[&str]| -> squeal_json::Value {
        let names = names.iter().map(|&n| squeal_json::Value::from(n));
        names.collect::<Vec<_>>().into()
    };
    object! {"observed" => array![object! {
        "testFile" => object! {"project" => f.project.clone(), "path" => f.path.clone()},
        "paths" => list(paths), "directories" => list(folders)
    }]}
}

/// With all of these reads from the start, and none of the past.
fn fresh(t: &Scratch, observed: squeal_json::Value) -> (String, Names) {
    let (key, (_, inputs)) = whole(t, observed);
    (key, inputs)
}

fn whole(t: &Scratch, observed: squeal_json::Value) -> (String, (Vec<String>, Names)) {
    let seed = Seed {
        observed: Some(observed),
        ..Seed::default()
    };
    let mut e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
    e.hold_until(Some(u64::MAX));
    let mut reads = Reads::default();
    let seen = settle_with(&mut e, 0, &mut reads);
    let told = reads.told(&e);
    e.shutdown().unwrap();
    (seen.key, told)
}

/// The writes until the worktree is ready, and what the last list says.
#[derive(Default)]
struct Seen {
    looks: usize,
    kept: usize,
    key: String,
    inputs: Names,
}
impl Seen {
    fn list(&mut self, e: &WorktreeEngine, index: &Index) {
        let file = e.inventory_files().next().unwrap();
        let key = index.get(e.ledger(), &file).unwrap();
        let name = |&id| String::from_utf8(e.ledger().paths().require(id).unwrap().into());
        self.inputs = key.inputs.iter().map(|id| name(id).unwrap()).collect();
    }
}

fn settle(e: &mut WorktreeEngine, now: u64) -> Seen {
    settle_with(e, now, &mut Reads::default())
}

/// What a copy of the test file's list says, as the daemon keeps one.
#[derive(Default)]
struct Reads {
    list: Option<ClosureList>,
    inputs: Names,
}
impl Reads {
    fn take(&mut self, e: &WorktreeEngine) {
        let (index, list) = match e.pending() {
            Some((_, Write::Inventory(index))) => {
                let file = e.inventory_files().next().unwrap();
                let key = index.get(e.ledger(), &file).unwrap();
                (index, Some(key.closure().unwrap()))
            }
            Some((_, Write::Kept(index, files))) => {
                let old = self.list.as_ref();
                let list = old.map(|l| l.with(e.ledger(), &files[0].names).unwrap());
                (index, list)
            }
            _ => return,
        };
        let mut seen = Seen::default();
        seen.list(e, index);
        (self.list, self.inputs) = (list, seen.inputs);
    }
    /// The list in its order, and the paths that count as inputs.
    fn told(&self, e: &WorktreeEngine) -> (Vec<String>, Names) {
        let list = self.list.as_ref().unwrap();
        let names = list.slots().enumerate();
        let names = names.map(|(at, _)| list.name(e.ledger(), at).unwrap());
        (names.collect(), self.inputs.clone())
    }
}

fn settle_with(e: &mut WorktreeEngine, now: u64, reads: &mut Reads) -> Seen {
    let mut seen = Seen::default();
    until(|| {
        e.step(now, 1000).unwrap();
        reads.take(e);
        if let Some((token, write)) = e.pending() {
            match write {
                Write::Revision(_) => seen.looks += 1,
                Write::Inventory(index) => seen.list(e, index),
                Write::Kept(index, files) => {
                    assert_eq!(files.len(), 1);
                    seen.kept += 1;
                    seen.list(e, index);
                }
                Write::Results(_) => panic!("ran"),
            }
            e.ack(token).unwrap();
        }
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        e.control().ready
    });
    seen.key = e.status().files[0].key.clone();
    seen
}

fn started(t: &Scratch) -> (WorktreeEngine, String) {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.hold_until(Some(u64::MAX));
    let key = settle(&mut e, 0).key;
    (e, key)
}

/// As the daemon hands it over: the store has no key for the file any more.
fn news(e: &mut WorktreeEngine, told: &squeal_json::Value) -> bool {
    let file = e.status().files[0].file.clone();
    e.take_news(&[(Some(told), &[])], Some(&[file]), false)
        .unwrap()
}

/// What the watch tells comes a little later, and only the time that a step is
/// given lets it out.
fn told(e: &mut WorktreeEngine, now: &mut u64, moved: impl Fn(&WorktreeEngine) -> bool) -> Seen {
    let mut all = Seen::default();
    until(|| {
        *now += 50;
        let seen = settle(e, *now);
        all.looks += seen.looks;
        all.key = seen.key;
        moved(e)
    });
    all
}

fn key(e: &WorktreeEngine) -> String {
    e.status().files[0].key.clone()
}

/// What a person does once the names are told, and the name that comes by it.
type Later = fn(&Scratch);

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn names_that_are_nowhere_here_move_nothing_until_they_come() {
    let cases: [(&[&str], Later); 8] = [
        (&["src/none"], |t| t.write("src/none", "now")),
        (&["none.log"], |t| t.write("none.log", "now")),
        (&["later/none"], |t| {
            fs::create_dir(t.0.join("repo/later")).unwrap();
            t.write("later/none", "now");
        }),
        (&["later/deep/er/none", "src/other"], |t| {
            fs::create_dir_all(t.0.join("repo/later/deep/er")).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            t.write("later/deep/er/none", "now");
        }),
        // A repository of its own, into which git does not look.
        (&["later/none"], |t| {
            fs::create_dir(t.0.join("repo/later")).unwrap();
            scratch::git(t, &["init", "-q", "later"]);
            std::thread::sleep(Duration::from_millis(100));
            t.write("later/none", "now");
        }),
        // Ignored once it is there.
        (&["made/new/none"], |t| {
            fs::create_dir_all(t.0.join("repo/made/new")).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            t.write("made/new/none", "now");
        }),
        // It comes whole, by one rename.
        (&["made/new/none"], |t| {
            fs::create_dir_all(t.0.join("aside/new")).unwrap();
            fs::write(t.0.join("aside/new/none"), "now").unwrap();
            fs::rename(t.0.join("aside"), t.0.join("repo/made")).unwrap();
        }),
        // A link that the name goes through then.
        (&["later/none"], |t| {
            symlink(".tmp/b", t.0.join("repo/later")).unwrap();
        }),
    ];
    for (n, (paths, later)) in cases.into_iter().enumerate() {
        let t = worktree("come", "");
        let (mut e, before) = started(&t);
        let reads = evidence(&e, paths, &[]);
        assert!(news(&mut e, &reads), "{paths:?}");
        assert!(matches!(e.pending(), Some((_, Write::Kept(..)))), "{n}");
        assert!(e.kept_stands()());
        let seen = settle(&mut e, 0);
        assert_eq!((seen.looks, seen.kept), (0, 1), "{n}: {paths:?}");
        assert_eq!(seen.key, before, "{n}: {paths:?}");
        assert!(paths.iter().all(|&p| seen.inputs.contains(p)), "{n}");
        assert_eq!(fresh(&t, reads.clone()), (seen.key, seen.inputs), "{n}");
        // The same once more is no news, but the store lost the key again.
        assert!(news(&mut e, &reads));
        assert_eq!(settle(&mut e, 0).looks, 0, "{n}: {paths:?}");
        later(&t);
        let mut now = 0;
        told(&mut e, &mut now, |e| key(e) != before);
        // The folder can have come in two steps, each with a look.
        let whole = fresh(&t, reads).0;
        told(&mut e, &mut now, |e| key(e) == whole);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn any_other_news_is_looked_at_as_before() {
    let cases: [(&[&str], &[&str]); 11] = [
        (&["src/one"], &[]),
        (&["src/none", "src/one"], &[]),
        // A folder stands there, or a link.
        (&["src"], &[]),
        (&["out"], &[]),
        // Behind a link, that git ignores or not.
        (&[".tmp/link/none"], &[]),
        (&["out/none"], &[]),
        // The watch does not go into it for names that it was not told.
        (&[".tmp/a/none"], &[]),
        (&[".tmp/a/here"], &[]),
        (&["src/none"], &["src"]),
        (&["src/none"], &["later"]),
        // The install answers for it, which has a look of its own.
        (&["later/node_modules/.package-lock.json"], &[]),
    ];
    for (paths, folders) in cases {
        let t = worktree("other", "");
        let (mut e, _) = started(&t);
        let reads = evidence(&e, paths, folders);
        assert!(news(&mut e, &reads), "{paths:?} {folders:?}");
        assert!(e.pending().is_none(), "{paths:?} {folders:?}");
        let seen = settle(&mut e, 0);
        assert_eq!(seen.kept, 0, "{paths:?} {folders:?}");
        assert!(seen.looks > 0, "{paths:?} {folders:?}");
        assert_eq!(fresh(&t, reads).0, seen.key, "{paths:?} {folders:?}");
        e.shutdown().unwrap();
    }
}

/// The look finds no file, but the engine has not heard yet that it went.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_has_just_gone_is_an_edit() {
    let t = worktree("gone", "");
    let (mut e, _) = started(&t);
    fs::remove_file(t.0.join("repo/src/one")).unwrap();
    let reads = evidence(&e, &["src/one"], &[]);
    assert!(news(&mut e, &reads));
    assert!(e.pending().is_none());
    let whole = fresh(&t, reads).0;
    told(&mut e, &mut 0, |e| key(e) == whole);
    e.shutdown().unwrap();
}

/// A loaded name can stand for another one, by a link of the project, and a
/// file of `runtimeFiles` is no input unless a run loaded it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_name_that_a_run_loaded_is_looked_at_where_links_or_the_policy_say_more() {
    for (name, link, stands) in [
        ("src/x.mjs", None, true),
        ("src/x.mjs", Some("src/x.js"), false),
        ("src/m", None, false),
    ] {
        let t = loads("load");
        if let Some(link) = link {
            symlink("one", t.0.join("repo").join(link)).unwrap();
        }
        let (mut e, _) = started(&t);
        let reads = evidence(&e, &[name], &[]);
        assert!(news(&mut e, &reads));
        let seen = settle(&mut e, 0);
        assert_eq!(seen.kept == 1, stands, "{name} {link:?}");
        assert_eq!(seen.looks == 0, stands, "{name} {link:?}");
        assert_eq!(fresh(&t, reads), (seen.key, seen.inputs), "{name} {link:?}");
        e.shutdown().unwrap();
    }
}

/// A name behind a link is not there, and then the link leads to where it is.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_link_that_leads_elsewhere_later_brings_the_name() {
    for link in [".tmp/link", "out"] {
        let t = worktree("lead", "");
        let (mut e, _) = started(&t);
        let name = format!("{link}/none");
        let reads = evidence(&e, &[&name], &[]);
        assert!(news(&mut e, &reads));
        assert_eq!(settle(&mut e, 0).kept, 0, "{link}");
        let at = t.0.join("repo").join(link);
        fs::remove_file(&at).unwrap();
        symlink(t.0.join("repo/.tmp/b"), &at).unwrap();
        let whole = fresh(&t, reads).0;
        told(&mut e, &mut 0, |e| key(e) == whole);
        e.shutdown().unwrap();
    }
}

/// Between the look and the write, which asks once more.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_comes_before_the_write_is_seen_by_it() {
    let comes: [Later; 3] = [
        |t| t.write("src/none", "now"),
        |t| fs::create_dir(t.0.join("repo/src/none")).unwrap(),
        |t| symlink("one", t.0.join("repo/src/none")).unwrap(),
    ];
    for later in comes {
        let t = worktree("race", "");
        let (mut e, _) = started(&t);
        let reads = evidence(&e, &["src/none"], &[]);
        assert!(news(&mut e, &reads));
        let absent = e.kept_stands();
        assert!(absent());
        later(&t);
        assert!(!absent());
        // The daemon then writes no key, and asks for the long way.
        let (token, _) = e.pending().unwrap();
        e.ack(token).unwrap();
        let file = e.status().files[0].file.clone();
        e.restore_keys(&[file], false).unwrap();
        let seen = settle(&mut e, 0);
        assert!(seen.looks > 0);
        assert_eq!(fresh(&t, reads).0, seen.key);
        e.shutdown().unwrap();
    }
}

/// The watch tells of an edit while the store does not take the write yet. The
/// key would come back only to go again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_that_is_known_before_the_write_is_seen_by_it() {
    let t = worktree("edit", "");
    let (mut e, _) = started(&t);
    let reads = evidence(&e, &["src/none", "src/one"], &[]);
    assert!(news(&mut e, &reads));
    settle(&mut e, 0);
    let more = evidence(&e, &["src/later"], &[]);
    assert!(news(&mut e, &more));
    let stands = e.kept_stands();
    let mut now = 0;
    for _ in 0..5 {
        now += 50;
        e.step(now, 1000).unwrap();
        assert!(stands());
    }
    t.write("src/one", "edited");
    until(|| {
        now += 50;
        e.step(now, 1000).unwrap();
        assert!(matches!(e.pending(), Some((_, Write::Kept(..)))));
        !stands()
    });
    // No other news goes the short way before that edit is looked at.
    let (token, _) = e.pending().unwrap();
    e.ack(token).unwrap();
    let last = evidence(&e, &["src/last"], &[]);
    assert!(news(&mut e, &last));
    assert!(e.pending().is_none());
    let seen = settle(&mut e, now);
    assert!(seen.looks > 0);
    let paths = ["src/none", "src/one", "src/later", "src/last"];
    let all = evidence(&e, &paths, &[]);
    assert_eq!(fresh(&t, all).0, seen.key);
    e.shutdown().unwrap();
}

/// The run goes on, and its result is the one of the key that stands. A name
/// that comes during the run is not in it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_of_meanwhile_keeps_its_result_unless_the_name_comes() {
    for comes in [false, true] {
        let t = worktree(
            "meanwhile",
            "fs.appendFileSync('../ran','1');await pause();",
        );
        fs::write(t.0.join("gate"), "").unwrap();
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        settle(&mut e, 0);
        let before = key(&e);
        let file = e.status().files[0].file.clone();
        e.request(&[file], 60_000).unwrap();
        until(|| {
            assert!(pump(&mut e, 0).is_none());
            t.0.join("entered").exists()
        });
        let reads = evidence(&e, &["src/none"], &[]);
        assert!(news(&mut e, &reads));
        assert!(matches!(e.pending(), Some((_, Write::Kept(..)))));
        assert!(pump(&mut e, 0).is_none());
        assert!(matches!(e.status().files[0].phase, Some(Phase::Running(_))));
        if comes {
            t.write("src/none", "now");
        }
        fs::remove_file(t.0.join("gate")).unwrap();
        let batch = result(&mut e, 0);
        if comes {
            // Refused, or a pass at the key of before.
            let mut now = 0;
            until(|| {
                now += 10;
                pump(&mut e, now);
                let f = &e.status().files[0];
                f.current && f.key != before
            });
        } else {
            assert_eq!(batch.files[0].decision, Decision::Accepted);
            let f = &e.status().files[0];
            assert!(f.current);
            assert_eq!(f.key, before);
        }
        let ran = fs::read_to_string(t.0.join("ran")).unwrap();
        assert_eq!(ran.len(), 1 + usize::from(comes));
        e.shutdown().unwrap();
    }
}
