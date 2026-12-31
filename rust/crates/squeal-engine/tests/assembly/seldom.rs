//! 032-1220: a worktree where nothing happens is looked at less and less often,
//! and everything that happens there is still seen as soon as before.
#![cfg(target_os = "linux")]
use super::linked_folders::{npm, package, write};
use super::linked_modules::node_test;
use super::scratch::git;
use super::*;
use squeal_scheduler::{Ask, Grant};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

#[path = "seldom/latest.rs"]
mod latest;

const TICK: u64 = 30_000;
/// Loads a module that nobody knew of, and ends when the gate is gone.
const GATED: &str = "await import(['.','late-'+n+'.mjs'].join('/'));\
    fs.writeFileSync('../entered','');\
    while(fs.existsSync('../gate'))await new Promise(r=>setTimeout(r,5));";

struct Idle {
    t: Scratch,
    e: WorktreeEngine,
    now: u64,
    /// How far the clock of the wall is ahead of the other one.
    ahead: i64,
    /// How many runs may still begin.
    grants: usize,
    /// The looks that were written down. One that judges a run is not.
    looks: usize,
}

impl Idle {
    /// A commit, and a current result of its only test.
    fn new(t: Scratch) -> Self {
        Self::seeded(t, Seed::default())
    }
    fn seeded(t: Scratch, seed: Seed) -> Self {
        commit(&t);
        // It does what the test wants during the next `git status`, or after it.
        let (tool, repo) = (t.0.join("git"), t.0.join("repo"));
        let (tool, repo) = (tool.to_str().unwrap(), repo.to_str().unwrap());
        let script = format!(
            "#!/bin/sh\ncase \" $* \" in *' status '*)\n\
             if [ -e {tool}.fails ]; then /bin/rm {tool}.fails; exit 3; fi\n\
             if [ -e {tool}.event ]; then /bin/rm {tool}.event\n\
             /usr/bin/git \"$@\"; code=$?; : > {repo}/came; /bin/rm {repo}/came; exit $code; fi;;\n\
             esac\nexec /usr/bin/git \"$@\"\n"
        );
        fs::write(tool, script).unwrap();
        fs::set_permissions(tool, fs::Permissions::from_mode(0o755)).unwrap();
        let mut e = WorktreeEngine::start(t.reg_with(tool.into()), seed, 0).unwrap();
        let first = result(&mut e, 0);
        assert_eq!(first.files[0].decision, Decision::Accepted);
        let mut idle = Self {
            t,
            e,
            now: 0,
            ahead: 1_000,
            grants: usize::MAX,
            looks: 0,
        };
        idle.settle();
        idle
    }
    /// Tests of which none may run yet. Each has `body` in it. `lists`: and all
    /// of them list the folder `made`, which git ignores. A run of node:test
    /// says nothing of folders, so the store does.
    fn held(t: Scratch, body: &str, lists: bool) -> Self {
        t.write(".gitignore", "made/\n");
        t.write(
            "squeal.config.json",
            r#"{"nodeTest":[{"name":"p","include":["*.test.mjs"]}],"runner":{"tierSize":1},
            "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
        );
        fs::create_dir_all(t.0.join("repo/made")).unwrap();
        let mut rows = vec![];
        for n in ["a", "b", "c"] {
            let file = object! {"project"=>"p","path"=>format!("{n}.test.mjs")};
            let row = object! {"testFile"=>file,"paths"=>array![],"directories"=>array!["made"]};
            rows.push(row);
            t.write(&format!("late-{n}.mjs"), "export default 1;");
            let test = format!(
                "import test from 'node:test';import fs from 'node:fs';const n='{n}';
                 test('works',async()=>{{{body}}});"
            );
            t.write(&format!("{n}.test.mjs"), &test);
        }
        commit(&t);
        let observed = object! {"observed"=>rows};
        let seed = Seed {
            observed: lists.then_some(observed),
            ..Seed::default()
        };
        // What changed just now has no times to compare.
        std::thread::sleep(Duration::from_millis(100));
        let e = WorktreeEngine::start(t.reg(), seed, 0).unwrap();
        let mut idle = Self {
            t,
            e,
            now: 0,
            ahead: 1_000,
            grants: 0,
            looks: 0,
        };
        idle.settle();
        idle
    }
    /// One of them runs, and all that follows from it is done.
    #[track_caller]
    fn run(&mut self) {
        self.grants = 1;
        self.end_run();
    }
    #[track_caller]
    fn end_run(&mut self) {
        let left = |idle: &Self| idle.e.status().files.iter().filter(|f| !f.current).count();
        let before = left(self);
        until(|| {
            self.now += 25;
            self.settle();
            left(self) < before
        });
        for _ in 0..20 {
            self.now += 25;
            self.settle();
        }
        assert_eq!(left(self), before - 1);
    }
    /// How many looks follow when the next of the `GATED` ones ends after `change`.
    #[track_caller]
    fn looks_after_run(&mut self, change: impl FnOnce(&Scratch)) -> usize {
        let (gate, entered) = (self.t.0.join("gate"), self.t.0.join("entered"));
        fs::write(&gate, "").unwrap();
        fs::remove_file(&entered).unwrap();
        self.grants = 1;
        until(|| {
            self.now += 5;
            self.step();
            entered.exists()
        });
        let before = self.looks;
        change(&self.t);
        fs::remove_file(&gate).unwrap();
        // The folder is an input of all of them, so more than one can be due.
        for _ in 0..20 {
            self.now += 25;
            self.settle();
        }
        self.looks - before
    }
    /// All that there is to do at this moment. True: with a look at the tree.
    #[track_caller]
    fn settle(&mut self) -> bool {
        let before = self.looks;
        until(|| {
            let wrote = self.step();
            let c = self.e.control();
            !wrote && c.ready && !c.running
        });
        self.looks > before
    }
    /// True if it had something to write.
    fn step(&mut self) -> bool {
        let grants = &mut self.grants;
        let grant = |ask: Ask| {
            *grants = grants.checked_sub(1)?;
            Some(Grant::local(ask.want))
        };
        let at = self.now as i64 + self.ahead;
        self.e.step_with(self.now, at, grant, |_| {}).unwrap();
        let Some((token, write)) = self.e.pending() else {
            return false;
        };
        self.looks += usize::from(matches!(write, Write::Revision(_)));
        self.e.ack(token).unwrap();
        true
    }
    /// The next moment at which the engine asks for itself.
    #[track_caller]
    fn tick(&mut self) -> bool {
        self.now += TICK;
        self.settle()
    }
    /// Until the next look is five minutes away.
    #[track_caller]
    fn sleep(&mut self) {
        let looks = (0..15).filter(|_| self.tick()).count();
        assert!((3..=4).contains(&looks), "{looks}");
    }
    /// As the loop of the daemon does it, until the event is dealt with.
    #[track_caller]
    fn told(&mut self) {
        let from = self.now;
        until(|| {
            self.now += 25;
            assert!(self.now < from + TICK, "seen by its time only");
            self.settle()
        });
    }
    /// Seen at the next tick, and then nothing waits longer than before.
    #[track_caller]
    fn sees(&mut self, what: &str) {
        assert!(self.tick(), "{what}");
        assert!(self.tick(), "after {what}");
        self.sleep();
    }
    #[track_caller]
    fn ends(&mut self, wanted: &Outcome) {
        let status = self.e.status();
        let file = &status.files[0];
        assert!(file.current, "{status:?}");
        assert_eq!(&file.known.as_ref().unwrap().states[0].outcome, wanted);
    }
}

fn commit(t: &Scratch) {
    git(t, &["add", "."]);
    let who = ["-c", "user.name=test", "-c", "user.email=test@example.org"];
    let commit = ["commit", "-q", "--allow-empty", "-m", "one"];
    git(t, &[&who[..], &commit[..]].concat());
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn each_look_that_finds_nothing_doubles_the_pause() {
    for quiet in [false, true] {
        let mut idle = Idle::new(Scratch::new("doubles"));
        if quiet {
            assert!(idle.e.quiet().unwrap());
        }
        let host = idle.e.status().hosts;
        let looks: Vec<_> = (1..=45).filter(|_| idle.tick()).collect();
        assert_eq!(looks, [1, 3, 7, 15, 25, 35, 45], "{quiet}");
        assert_eq!(idle.e.control().quiet, quiet);
        assert_eq!(idle.e.status().hosts, host);
        idle.e.shutdown().unwrap();
    }
}

/// A run that ended is no reason to look for edits more often (032-1284).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_that_ends_leaves_the_long_pause_as_it_was() {
    let mut seen = vec![];
    let module = "await import(['.','late-'+n+'.mjs'].join('/'));";
    // Nobody had a reason to look at these before: git does not name them.
    let ignored = "fs.readFileSync(['.','made','late-'+n].join('/'));";
    let missing = "fs.existsSync(['.','none','late-'+n].join('/'));";
    for (what, body, lists) in [
        ("nothing", "", false),
        ("a module", module, false),
        ("a module beside a folder", module, true),
        ("an ignored file", ignored, false),
        ("a missing name", missing, false),
    ] {
        let t = Scratch::new("runs");
        fs::create_dir(t.0.join("repo/made")).unwrap();
        for n in ["a", "b", "c"] {
            t.write(&format!("made/late-{n}"), "1");
        }
        let mut idle = Idle::held(t, body, lists);
        idle.sleep();
        let looks = |idle: &mut Idle, ticks: usize| {
            let looks = (1..=ticks).filter(|_| idle.tick());
            looks.collect::<Vec<_>>()
        };
        let mut after = vec![];
        for _ in 0..2 {
            idle.run();
            after.push(looks(&mut idle, 8));
        }
        idle.t.write("extra", "");
        idle.told();
        idle.run();
        let edited = looks(&mut idle, 8);
        idle.e.shutdown().unwrap();
        seen.push((what, after, edited));
    }
    println!("looks at rest: {seen:?}");
    for (what, after, edited) in seen {
        assert_eq!(after, [vec![], vec![]], "{what}");
        assert_eq!(edited, [1, 3, 7], "{what}");
    }
}

/// The look that closes the listing for a finished run is enough, unless
/// something moved that the one before it could find.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_that_ends_needs_one_look_for_its_listing() {
    let mut seen = vec![];
    for what in ["nothing", "edit", "file", "came", "went", "HEAD", "exclude"] {
        let mut idle = Idle::held(Scratch::new("one-look"), GATED, true);
        idle.run();
        idle.sleep();
        let repo = idle.t.0.join("repo");
        let looks = idle.looks_after_run(|t| match what {
            "edit" => fs::write(repo.join("n.mjs"), "export default 2;").unwrap(),
            "file" => fs::write(repo.join("new.mjs"), "").unwrap(),
            // No event tells of these two.
            "came" => fs::write(repo.join("made/came"), "").unwrap(),
            "went" => {
                fs::write(repo.join("made/went"), "").unwrap();
                fs::remove_file(repo.join("made/went")).unwrap();
            }
            "HEAD" => commit(t),
            "exclude" => {
                fs::create_dir_all(repo.join(".git/info")).unwrap();
                fs::write(repo.join(".git/info/exclude"), "nothing\n").unwrap();
            }
            _ => (),
        });
        seen.push((what, looks));
        idle.e.shutdown().unwrap();
    }
    println!("looks for a listing: {seen:?}");
    assert_eq!(seen[0], ("nothing", 1));
    for (what, looks) in &seen[1..] {
        assert!(*looks > 1, "{what}: {looks}");
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_during_a_long_pause_is_seen_at_once() {
    let mut idle = Idle::new(Scratch::new("edit"));
    idle.sleep();
    assert!(!idle.tick());
    idle.t.write("n.mjs", "export default 2;");
    idle.told();
    until(|| {
        idle.settle();
        idle.e.status().files[0].current
    });
    idle.ends(&Outcome::Fail);
    assert!(idle.tick());
    idle.e.shutdown().unwrap();
}

/// What came and went leaves no trace that a look could find.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_event_during_a_look_that_finds_nothing_ends_the_long_pause() {
    let mut idle = Idle::new(Scratch::new("during"));
    idle.sleep();
    let event = idle.t.0.join("git.event");
    fs::write(&event, "").unwrap();
    let waited = (1..).find(|_| idle.tick()).unwrap();
    assert_eq!(waited, 10);
    assert!(!event.exists());
    idle.told();
    assert!(idle.tick());
    idle.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_look_that_fails_or_that_somebody_asks_for_ends_the_long_pause() {
    let mut idle = Idle::new(Scratch::new("asked"));
    idle.sleep();
    idle.e.reconcile();
    assert!(idle.settle());
    assert!(idle.tick());
    idle.sleep();
    let at = idle.now as i64 + idle.ahead;
    assert!(idle.e.confirm_inputs(at).unwrap());
    assert!(idle.tick());
    idle.sleep();
    let fails = idle.t.0.join("git.fails");
    fs::write(&fails, "").unwrap();
    idle.now += 10 * TICK;
    until(|| {
        idle.e.step(idle.now, idle.now as i64 + idle.ahead).unwrap();
        !fails.exists()
    });
    assert!(!idle.e.control().ready);
    idle.now += 1_000;
    assert!(idle.settle());
    assert!(idle.tick());
    idle.e.shutdown().unwrap();
}

/// None of this brings an event: `.git` is not watched.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_another_git_does_is_seen_at_the_next_tick() {
    let mut idle = Idle::new(Scratch::new("git-moves"));
    idle.sleep();
    commit(&idle.t);
    idle.sees("a commit");
    git(&idle.t, &["checkout", "-q", "-b", "other"]);
    commit(&idle.t);
    git(&idle.t, &["pack-refs", "--all"]);
    idle.sees("a commit on another branch");
    // The same files and the same index.
    git(&idle.t, &["branch", "older", "HEAD~1"]);
    git(&idle.t, &["symbolic-ref", "HEAD", "refs/heads/older"]);
    idle.sees("another HEAD alone");
    git(&idle.t, &["update-index", "--assume-unchanged", "n.mjs"]);
    idle.sees("another index");
    let info = idle.t.0.join("repo/.git/info");
    fs::create_dir_all(&info).unwrap();
    fs::write(info.join("exclude"), "nothing\n").unwrap();
    idle.sees("another list of ignored files");
    git(&idle.t, &["config", "core.excludesFile", "/none"]);
    idle.sees("another setting");
    assert!(!idle.tick());
    idle.e.shutdown().unwrap();
}

/// Nothing tells of a list of ignored files that the settings name. Its look
/// comes with the pause, and it is not the last one for so long.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_look_that_finds_something_ends_the_long_pause() {
    let t = Scratch::new("finds");
    let list = t.0.join("ignored");
    fs::write(&list, "").unwrap();
    git(&t, &["config", "core.excludesFile", list.to_str().unwrap()]);
    let mut idle = Idle::new(t);
    idle.t.write("extra", "");
    idle.told();
    assert!(idle.tick());
    idle.sleep();
    let revision = idle.e.status().revision;
    fs::write(&list, "extra\n").unwrap();
    let waited = (1..).find(|_| idle.tick()).unwrap();
    assert!((2..=10).contains(&waited), "{waited}");
    assert!(idle.e.status().revision > revision);
    assert!(idle.tick());
    idle.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_library_outside_the_worktree_is_still_seen_within_30_seconds() {
    let t = node_test("library");
    package(&t.0.join("dep"), "dep", "export default 1;");
    npm(&t.0.join("repo"), "dep");
    let mut idle = Idle::new(t);
    idle.sleep();
    for (n, wanted) in [(2, Outcome::Fail), (1, Outcome::Pass)] {
        let index = idle.t.0.join("dep/index.js");
        write(&index, &format!("export default {n};"));
        assert!(idle.tick());
        until(|| {
            idle.settle();
            idle.e.status().files[0].current
        });
        idle.ends(&wanted);
        idle.sleep();
    }
    idle.e.shutdown().unwrap();
}

/// Nothing watches a folder that git ignores.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_name_in_an_ignored_folder_that_a_test_lists_is_seen_at_the_next_tick() {
    let t = Scratch::new("lists");
    t.write(".gitignore", "made/\n");
    let made = t.0.join("repo/made");
    fs::create_dir_all(made.join("deep")).unwrap();
    let evidence = object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"app","path"=>"a.test.mjs"},"paths"=>array![],"directories"=>array!["made/deep", "made/later"]}]};
    let seed = Seed {
        observed: Some(evidence),
        ..Seed::default()
    };
    let mut idle = Idle::seeded(t, seed);
    for change in ["file", "folder", "moved", "away"] {
        // What changed just now has no times to compare: here the times tell.
        let settle = || std::thread::sleep(Duration::from_millis(100));
        settle();
        idle.sleep();
        assert!(!idle.tick());
        let key = idle.e.status().files[0].key.clone();
        match change {
            "file" => fs::write(made.join("deep/one"), "").unwrap(),
            "folder" => fs::create_dir(made.join("later")).unwrap(),
            "moved" => fs::rename(made.join("later"), made.join("aside")).unwrap(),
            _ => fs::remove_file(made.join("deep/one")).unwrap(),
        }
        settle();
        assert!(idle.tick(), "{change}");
        until(|| {
            idle.settle();
            idle.e.status().files[0].current
        });
        assert_ne!(idle.e.status().files[0].key, key, "{change}");
    }
    idle.e.shutdown().unwrap();
}

/// The clock of the engine stands still while the computer sleeps.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_first_tick_after_a_sleep_looks_at_the_tree() {
    let mut idle = Idle::new(Scratch::new("sleeps"));
    idle.sleep();
    idle.ahead += 3_600_000;
    assert!(idle.tick());
    // A clock that is set back delays nothing.
    idle.ahead -= 7_200_000;
    let waited = (1..).find(|_| idle.tick()).unwrap();
    assert!(waited <= 10, "{waited}");
    idle.e.shutdown().unwrap();
}

/// Mounts of its own need a user namespace, so the test `name` runs again in
/// one. True: this is that run.
fn in_own_mounts(name: &str) -> bool {
    const OWN: &str = "SQUEAL_TEST_OWN_MOUNTS";
    if std::env::var_os(OWN).is_some() {
        return true;
    }
    let inside = |args: &[&str]| {
        let mut cmd = Command::new("unshare");
        cmd.args(["--user", "--map-root-user", "--mount"]);
        cmd.args(args).env(OWN, "1").output()
    };
    if !inside(&["true"]).is_ok_and(|out| out.status.success()) {
        eprintln!("not tested: this host allows no user namespace");
        return false;
    }
    let exe = std::env::current_exe().unwrap();
    let name = format!("seldom::{name}");
    let args = [exe.to_str().unwrap(), "--include-ignored", "--exact", &name];
    let out = inside(&[&args[..], &["--nocapture"]].concat()).unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let good = out.status.success() && said.contains("1 passed");
    assert!(good, "{said}\n{}", String::from_utf8_lossy(&out.stderr));
    false
}

fn mount(args: &[&str], at: &Path) {
    let done = Command::new(args[0]).args(&args[1..]).arg(at).status();
    assert!(done.unwrap().success(), "{args:?} {at:?}");
}

/// The same bytes come over a folder while a test runs, so no look finds a
/// change. New watches must follow at the end of the run, not at the next tick,
/// or the next edit there is seen late.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_folder_that_is_mounted_during_a_run_is_watched_at_its_end() {
    if !in_own_mounts("a_folder_that_is_mounted_during_a_run_is_watched_at_its_end") {
        return;
    }
    // The run is listed again for a module that is new to it, or for an edit.
    for case in ["reads", "edit"] {
        let t = node_test(&format!("mounted-{case}"));
        let test = "import {test} from 'node:test';import fs from 'node:fs';\n\
                    import v from './src/v.mjs';import './c.mjs';\n\
                    test('v', async () => {\n\
                    await import(fs.readFileSync('../module','utf8'));\n\
                    fs.writeFileSync('../entered','');\n\
                    while(fs.existsSync('../gate'))await new Promise(r=>setTimeout(r,5));\n\
                    if (v !== 1) throw Error(`${v}`); });\n";
        t.write("a.test.mjs", test);
        for name in ["c.mjs", "one.mjs", "two.mjs"] {
            t.write(name, "");
        }
        fs::write(t.0.join("module"), "./one.mjs").unwrap();
        let (repo, other) = (t.0.join("repo"), t.0.join("other"));
        for dir in [&repo.join("src"), &other] {
            write(&dir.join("v.mjs"), "export default 1;");
        }
        let mut idle = Idle::new(t);
        let (gate, entered) = (idle.t.0.join("gate"), idle.t.0.join("entered"));
        fs::write(&gate, "").unwrap();
        fs::remove_file(&entered).unwrap();
        idle.t.write("a.test.mjs", &format!("{test}// again"));
        if case == "reads" {
            fs::write(idle.t.0.join("module"), "./two.mjs").unwrap();
        }
        let step = |idle: &mut Idle| {
            idle.now += 5;
            let at = idle.now as i64 + idle.ahead;
            let run = |ask: Ask| Some(Grant::local(ask.want));
            idle.e.step_with(idle.now, at, run, |_| {}).unwrap();
            if let Some((token, _)) = idle.e.pending() {
                idle.e.ack(token).unwrap();
            }
        };
        until(|| {
            step(&mut idle);
            entered.exists()
        });
        mount(
            &["mount", "--bind", other.to_str().unwrap()],
            &repo.join("src"),
        );
        if case == "edit" {
            idle.t.write("c.mjs", "// new");
            std::thread::sleep(Duration::from_millis(50));
        }
        fs::remove_file(&gate).unwrap();
        until(|| {
            step(&mut idle);
            let c = idle.e.control();
            c.ready && !c.running && idle.e.status().files[0].current
        });
        idle.ends(&Outcome::Pass);
        write(&other.join("v.mjs"), "export default 2;");
        let from = idle.now;
        until(|| {
            step(&mut idle);
            assert!(idle.now < from + TICK / 2, "{case}: seen by its time only");
            let status = idle.e.status();
            let file = &status.files[0];
            let known = file.known.as_ref().filter(|_| file.current);
            known.is_some_and(|k| k.states[0].outcome == Outcome::Fail)
        });
        idle.e.shutdown().unwrap();
        mount(&["umount", "--lazy"], &repo.join("src"));
    }
}

/// No event tells of a mount: the watches stay on what it hides.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_folder_that_is_mounted_over_another_is_seen_at_the_next_tick() {
    if !in_own_mounts("a_folder_that_is_mounted_over_another_is_seen_at_the_next_tick") {
        return;
    }
    let t = node_test("mounted");
    let test = "import {test} from 'node:test';\nimport v from './src/v.mjs';\n\
                test('v', () => { if (v !== 1) throw Error(`${v}`); });\n";
    t.write("a.test.mjs", test);
    let (repo, other) = (t.0.join("repo"), t.0.join("other"));
    write(&repo.join("src/v.mjs"), "export default 1;");
    write(&other.join("v.mjs"), "export default 2;");
    let mut idle = Idle::new(t);
    let current = |idle: &mut Idle, wanted| {
        until(|| {
            idle.settle();
            idle.e.status().files[0].current
        });
        idle.ends(&wanted);
    };
    idle.sleep();
    // Beside the worktree, as those of a container are.
    let beside = idle.t.0.join("repo2");
    fs::create_dir(&beside).unwrap();
    let bind = ["mount", "--bind", other.to_str().unwrap()];
    for change in [&bind[..], &["umount"]] {
        mount(change, &beside);
        assert!(!idle.tick(), "{change:?} beside");
    }
    mount(&bind, &repo.join("src"));
    assert!(idle.tick());
    current(&mut idle, Outcome::Fail);
    // There are new watches, on what is there now.
    for (dir, n, wanted) in [
        (&other, 1, Outcome::Pass),
        (&repo.join("src"), 2, Outcome::Fail),
    ] {
        write(&dir.join("v.mjs"), &format!("export default {n};"));
        let from = idle.now;
        until(|| {
            idle.now += 25;
            assert!(idle.now < from + TICK, "seen by its time only");
            idle.settle();
            let status = idle.e.status();
            let file = &status.files[0];
            let known = file.known.as_ref().filter(|_| file.current);
            known.is_some_and(|k| k.states[0].outcome == wanted)
        });
    }
    idle.sleep();
    mount(&["umount", "--lazy"], &repo.join("src"));
    assert!(idle.tick());
    current(&mut idle, Outcome::Pass);
    idle.e.shutdown().unwrap();
}
