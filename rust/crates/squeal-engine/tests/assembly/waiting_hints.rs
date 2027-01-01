//! 032-1401. A run ends in the moment in which the watch tells of a name. That
//! alone asks for no new listing: the name gets its look, and then the run its
//! own. Each change that matters still costs the run its result.
use super::missed_names::put;
use super::scratch::{git, paused, project, spec};
use super::*;

/// `data` is ignored and was there before. The test lists it and reads a file in
/// it. `gone.mjs` is an import that is not there. Another test asks for `.tmp`.
const BODY: &str = "const names=fs.readdirSync('data').filter(n=>n==='bad');\
const load=p=>import(/* @vite-ignore */ p).then(m=>m.default,()=>0);\
const value=fs.readFileSync('data/value','utf8');\
const gone=await load('./lib/gone.mjs');await pause();\
fs.writeFileSync('../done','');\
if(one!==1||gone||names.length||value!=='old')throw Error('wrong');";

struct Bed {
    t: Scratch,
    e: WorktreeEngine,
    now: u64,
    /// The listings and the looks for runs before the end.
    before: (u64, u64),
}
impl Bed {
    /// The test runs for an edit, its key has all that it reads, and it waits at
    /// the gate.
    fn new(name: &str, linked: bool) -> Self {
        let t = Scratch::new(name);
        project(&t, "data/\n.tmp/\n", &[], &["data/value"], "");
        put(&t, "lib/one.mjs", "export default 1;");
        test(&t, "a", BODY);
        test(&t, "z", "fs.existsSync('.tmp')");
        git(&t, &["add", "-A"]);
        if linked {
            link(&t);
        }
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        until(|| {
            pump(&mut e, 0);
            let files = e.status().files;
            files.len() == 2 && files.iter().all(|f| f.current)
        });
        let _ = fs::remove_file(t.0.join("entered"));
        let _ = fs::remove_file(t.0.join("done"));
        fs::write(t.0.join("gate"), "").unwrap();
        test(&t, "a", &format!("{BODY}/*edited*/"));
        e.reconcile();
        paused(&t, &mut e);
        let mut b = Self {
            t,
            e,
            now: 0,
            before: (0, 0),
        };
        // What the edit itself told of is looked at.
        for _ in 0..40 {
            b.now += 25;
            assert!(pump(&mut b.e, b.now).is_none());
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(b.e.control().ready && b.e.control().executing);
        b.before = (b.e.key_steps(), b.e.judging_looks());
        b
    }
    /// A bed in which a look for a name, and for what `change` tells of, is due in
    /// the very step that sees the end of the run. How many steps that takes, the first try finds.
    fn ended(name: &str, linked: bool, change: Change) -> Self {
        let mut last = 2;
        for _ in 0..5 {
            let mut b = Self::new(name, linked);
            let took = b.ends_in(last, change);
            if took == last {
                return b;
            }
            println!("ended in step {took}, not {last}");
            last = took;
            b.e.shutdown().unwrap();
        }
        panic!("the run ends each time in another step");
    }
    /// The step in which the run ended. The news of `change` are read in the one
    /// before `last`, and due in `last`.
    fn ends_in(&mut self, last: usize, change: Change) -> usize {
        fs::remove_file(self.t.0.join("gate")).unwrap();
        until(|| self.t.0.join("done").exists());
        for n in 1.. {
            std::thread::sleep(Duration::from_millis(250));
            if n + 1 == last {
                come_and_go(&self.t);
                change(&self.t);
            }
            if n == last {
                self.now += 600;
            }
            self.e.step(self.now, 1_000 + self.now as i64).unwrap();
            if !self.e.control().executing {
                return n;
            }
            assert!(n < 20, "{:?}", self.e.status());
            if let Some((token, _)) = self.e.pending() {
                self.e.ack(token).unwrap();
            }
        }
        unreachable!()
    }
    /// What the run that ended came to.
    fn first(&mut self) -> Decision {
        let mut batch = None;
        until(|| {
            self.now += 5;
            batch = pump(&mut self.e, self.now);
            batch.is_some()
        });
        batch.unwrap().files[0].decision
    }
    /// The result of each test in the end, without a hand that asks for a look.
    fn settles(&mut self, expected: &[(&str, Outcome)]) {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            self.now += 5;
            pump(&mut self.e, self.now);
            let s = self.e.status();
            let files = s.files.iter().filter(|f| f.current);
            let mut seen: Vec<_> = files
                .map(|f| (&*f.file.path, f.known.as_ref().unwrap().states[0].outcome))
                .collect();
            seen.sort_by_key(|(path, _)| *path);
            if seen == expected && s.ready {
                return;
            }
            assert!(Instant::now() < end, "{expected:?} {s:?}");
            std::thread::sleep(Duration::from_millis(4));
        }
    }
}

fn test(t: &Scratch, name: &str, body: &str) {
    let path = format!("{name}.test.mjs");
    spec(t, &path, body);
    let text = fs::read_to_string(t.0.join("repo").join(&path)).unwrap();
    t.write(&path, &format!("import one from './lib/one.mjs';{text}"));
}

/// The same folder as another worktree of the repository.
fn link(t: &Scratch) {
    let id = ["-c", "user.name=t", "-c", "user.email=t@t"];
    git(t, &[&id[..], &["commit", "-qm", "one"]].concat());
    let [repo, main] = ["repo", "main"].map(|n| t.0.join(n));
    fs::rename(&repo, &main).unwrap();
    let out = Command::new("/usr/bin/git")
        .args(["-C", main.to_str().unwrap(), "worktree", "add", "-q"])
        .args(["--detach", repo.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    for name in ["node_modules", "data"] {
        fs::rename(main.join(name), repo.join(name)).unwrap();
    }
}

/// The watch tells of this name, since a key has it, and the look finds nothing.
fn come_and_go(t: &Scratch) {
    put(t, ".tmp/new", "1");
    fs::remove_dir_all(t.0.join("repo/.tmp")).unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_came_and_went_costs_no_new_listing() {
    for linked in [false, true] {
        let mut b = Bed::ended("came", linked, |_| ());
        let (steps, looks) = b.before;
        assert_eq!(b.first(), Decision::Accepted);
        let listed = b.e.key_steps() - steps;
        let looked = b.e.judging_looks() - looks;
        // A Mac tells of it a little later, and then it meets the look.
        assert!(
            looked > 0 && listed <= u64::from(cfg!(target_os = "macos")),
            "{linked}"
        );
        b.settles(&[("a.test.mjs", Outcome::Pass), ("z.test.mjs", Outcome::Pass)]);
        b.e.shutdown().unwrap();
    }
}

type Change = fn(&Scratch);

/// What changes, and what the test says after it.
const CHANGES: [(&str, Change, Outcome); 6] = [
    // Git says nothing of it, so only the watch or a whole look does.
    (
        "an ignored file",
        |t| put(t, "data/value", "new"),
        Outcome::Fail,
    ),
    (
        "an import",
        |t| put(t, "lib/one.mjs", "export default 2;"),
        Outcome::Fail,
    ),
    (
        "a missing import",
        |t| put(t, "lib/gone.mjs", "export default 1;"),
        Outcome::Fail,
    ),
    ("a listed name", |t| put(t, "data/bad", "1"), Outcome::Fail),
    (
        "another listed name",
        |t| put(t, "data/new", "1"),
        Outcome::Pass,
    ),
    (
        "a folder moves",
        |t| {
            let data = t.0.join("repo/data");
            fs::rename(&data, t.0.join("repo/lib/data")).unwrap();
            fs::create_dir(&data).unwrap();
            fs::write(data.join("bad"), "1").unwrap();
        },
        Outcome::Fail,
    ),
];

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_in_the_moment_of_the_end_costs_the_run_its_result() {
    for linked in [false, true] {
        for (what, change, after) in CHANGES {
            println!("{what}, linked: {linked}");
            let mut b = Bed::ended("moment", linked, change);
            assert_ne!(b.first(), Decision::Accepted, "{what}");
            b.settles(&[("a.test.mjs", after), ("z.test.mjs", Outcome::Pass)]);
            b.e.shutdown().unwrap();
        }
    }
}

/// The look for the name is over, and nothing tells of the change yet.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_after_the_look_for_a_name_is_seen_by_the_look_for_the_run() {
    for (what, change, after) in CHANGES {
        for acknowledged in [false, true] {
            println!("{what}, {acknowledged}");
            let mut b = Bed::ended("between", false, |_| ());
            if acknowledged {
                let (token, write) = b.e.pending().unwrap();
                assert!(matches!(write, Write::Revision(_)));
                b.e.ack(token).unwrap();
            }
            change(&b.t);
            // The clock stands still: the watch's news of it is not due.
            let batch = result(&mut b.e, b.now);
            assert_ne!(batch.files[0].decision, Decision::Accepted, "{what}");
            b.settles(&[("a.test.mjs", after), ("z.test.mjs", Outcome::Pass)]);
            b.e.shutdown().unwrap();
        }
    }
}

/// The run is saved, and the name that the same news told of is listed soon.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_test_that_only_the_watch_tells_of_is_listed_soon() {
    for linked in [false, true] {
        let mut b = Bed::ended("listed", linked, |t| {
            test(t, "c", "if(one!==1)throw Error('wrong');")
        });
        b.settles(&[
            ("a.test.mjs", Outcome::Pass),
            ("c.test.mjs", Outcome::Pass),
            ("z.test.mjs", Outcome::Pass),
        ]);
        // No regular look at everything was due.
        assert!(b.now < 9_000, "{}", b.now);
        b.e.shutdown().unwrap();
    }
}

/// The bytes of the import go to and fro all the time while the run is judged,
/// and end as they were, or as the test fails with.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_that_comes_and_goes_during_the_look_leaves_no_wrong_result() {
    for (last, after) in [(1, Outcome::Pass), (2, Outcome::Fail)] {
        for pause in [0, 3, 40] {
            let mut b = Bed::ended("to-and-fro", false, |_| ());
            let path = b.t.0.join("repo/lib/one.mjs");
            let writer = std::thread::spawn(move || {
                let say = |n| fs::write(&path, format!("export default {n};")).unwrap();
                let end = Instant::now() + Duration::from_millis(800);
                while Instant::now() < end {
                    for n in [2, 1] {
                        say(n);
                        std::thread::sleep(Duration::from_millis(pause));
                    }
                }
                say(last);
            });
            while !writer.is_finished() {
                b.now += 5;
                pump(&mut b.e, b.now);
                std::thread::sleep(Duration::from_millis(4));
            }
            writer.join().unwrap();
            b.settles(&[("a.test.mjs", after), ("z.test.mjs", Outcome::Pass)]);
            b.e.shutdown().unwrap();
        }
    }
}

/// What changes the list of git gets the whole listing of before.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_of_the_rules_of_git_still_asks_for_a_new_listing() {
    for linked in [false, true] {
        let mut b = Bed::ended("rules", linked, |t| {
            t.write(".gitignore", "node_modules/\ndata/\n.tmp/\nother/\n")
        });
        b.settles(&[("a.test.mjs", Outcome::Pass), ("z.test.mjs", Outcome::Pass)]);
        assert!(b.e.key_steps() > b.before.0, "{linked}");
        b.e.shutdown().unwrap();
    }
}
