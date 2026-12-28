//! 032-784. Worktrees of one clone share what their tests asked for. A name that
//! one of them no longer needs may go, but no worktree may start the runs of
//! another by that, over and over.
use super::fixture::*;
use squeal_daemon::journal::Journal;
use squeal_engine::outcomes::Outcome;
use std::{
    fs,
    os::unix::fs::symlink,
    path::Path,
    time::{Duration, Instant},
};

/// The names hold the worktree's own mode, or the time.
const MODE: &str = "`tmp/opt-${mode}-${i}`";
const TIME: &str = "`data/opt-${at}-${i}`";
/// The same in a folder that Git ignores, and that is not there. The watch says
/// that it never came (032-1013).
const IGNORED: &str = "`tmp/opt-${at}-${i}`";

struct Trees {
    trees: Vec<(std::path::PathBuf, Journal)>,
    repo: Repo,
    now: Instant,
}

impl Trees {
    fn new(count: usize, name: &str, names: usize) -> Self {
        let test = format!(
            "import {{test}} from 'vitest';import fs from 'node:fs';
test('t',()=>{{const mode=fs.readFileSync('mode','utf8'),at=Date.now();fs.appendFileSync('../ran',mode+'\\n');
for(let i=0;i<{names};i++)if(fs.existsSync({name}))throw Error('found')}});"
        );
        let repo = Repo::init(|root| {
            fs::create_dir(root.join("data")).unwrap();
            for (name, text) in [
                ("package.json", r#"{"type":"module"}"#),
                (".gitignore", "node_modules/\ntmp/\n"),
                (
                    "vitest.config.mjs",
                    "export default {test:{cache:false,include:['*.test.mjs']}};",
                ),
                (
                    "squeal.config.json",
                    r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#,
                ),
                ("mode", "0"),
                ("data/one", ""),
                ("a.test.mjs", &test),
            ] {
                fs::write(root.join(name), text).unwrap();
            }
        });
        let mut trees = Self {
            trees: vec![],
            repo,
            now: Instant::now(),
        };
        for n in 0..count {
            let root = match n {
                0 => trees.repo.root.clone(),
                _ => {
                    let at = format!("../tree{n}");
                    let args = ["worktree", "add", "-q", "--detach", &at];
                    crate::common::git(&trees.repo.root, &args);
                    let root = trees.repo.root.parent().unwrap();
                    root.join(format!("tree{n}"))
                }
            };
            fs::create_dir(root.join("node_modules")).unwrap();
            let vitest = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../node_modules/vitest")
                .canonicalize();
            symlink(vitest.unwrap(), root.join("node_modules/vitest")).unwrap();
            fs::write(root.join("mode"), n.to_string()).unwrap();
            let journal = trees.repo.at(&root, &format!("first{n}"));
            trees.trees.push((root, journal));
        }
        trees
    }

    /// How often each worktree ran its test until none had anything to do.
    #[track_caller]
    fn settle(&mut self) -> Vec<usize> {
        let ran = self.repo.root.parent().unwrap().join("ran");
        let _ = fs::remove_file(&ran);
        let (start, mut calm) = (Instant::now(), Instant::now());
        while calm.elapsed() < Duration::from_millis(1200) {
            if !self.step() {
                calm = Instant::now();
            }
            let runs = self.runs();
            assert!(runs.iter().sum::<usize>() < 20, "without end: {runs:?}");
            assert!(start.elapsed() < Duration::from_secs(30), "{runs:?}");
        }
        self.runs()
    }

    /// Whether each has a result for what is there.
    fn step(&mut self) -> bool {
        std::thread::sleep(Duration::from_millis(2));
        let now = self.now.elapsed().as_millis() as u64;
        let mut current = true;
        for (_, j) in &mut self.trees {
            if j.engine().pending().is_none() {
                j.sync_shared().unwrap();
            }
            j.engine_mut().step_granted(now, 1000 + now as i64).unwrap();
            j.poll(1000 + now as i64).unwrap();
            let status = j.engine().status();
            current &= status.ready && status.files.iter().all(|f| f.current);
        }
        current
    }

    fn runs(&self) -> Vec<usize> {
        let ran = self.repo.root.parent().unwrap().join("ran");
        let text = fs::read_to_string(ran).unwrap_or_default();
        let of = |n: usize| text.lines().filter(|l| *l == n.to_string()).count();
        (0..self.trees.len()).map(of).collect()
    }

    fn outcome(&self, n: usize) -> Outcome {
        let file = self.trees[n].1.engine().status().files.remove(0);
        file.known.unwrap().states[0].outcome
    }

    fn edit(&self, n: usize) {
        let test = self.trees[n].0.join("a.test.mjs");
        let text = fs::read_to_string(&test).unwrap();
        fs::write(test, format!("{text}//\n")).unwrap();
    }

    fn restart(&mut self, name: &str) {
        for (n, (root, j)) in std::mem::take(&mut self.trees).into_iter().enumerate() {
            j.retire().unwrap();
            let j = self.repo.at(&root, &format!("{name}{n}"));
            self.trees.push((root, j));
        }
    }

    fn end(self) {
        for (_, j) in self.trees {
            j.retire().unwrap();
        }
    }
}

/// The reviewer's case first: two worktrees, and one name more than one file may
/// hold for others.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn worktrees_with_other_names_do_not_start_each_others_runs() {
    for (count, names) in [(2, 257), (2, 256), (3, 300)] {
        println!("{count} {names}");
        let mut t = Trees::new(count, MODE, names);
        // At most one more each: the first run of a file learns its inputs.
        let runs = t.settle();
        assert!(runs.iter().all(|&n| (1..=2).contains(&n)), "{runs:?}");
        // The names of the others stay the same, and so do their results.
        t.edit(0);
        let mut one = vec![0; count];
        one[0] = 1;
        assert_eq!(t.settle(), one, "after an edit");
        t.restart("again");
        assert_eq!(t.settle(), vec![0; count], "after a restart");
        t.edit(0);
        assert_eq!(t.settle(), one, "after a restart and an edit");
        // What each asked for is still an input of it.
        for (n, (root, _)) in t.trees.iter().enumerate() {
            fs::create_dir(root.join("tmp")).unwrap();
            fs::write(root.join(format!("tmp/opt-{n}-{}", names - 1)), "").unwrap();
        }
        t.settle();
        for n in 0..count {
            assert_eq!(t.outcome(n), Outcome::Fail, "{n}");
        }
        t.end();
    }
}

/// Each run asks for other names. Nothing can hold them all.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn names_that_are_new_in_each_run_start_no_runs_without_end() {
    for (count, name) in [(2, TIME), (3, TIME), (2, IGNORED)] {
        if name == IGNORED && !cfg!(target_os = "linux") {
            continue;
        }
        println!("{count} {name}");
        let mut t = Trees::new(count, name, 300);
        let runs = t.settle();
        assert!(runs.iter().all(|&n| (1..=2).contains(&n)), "{runs:?}");
        for turn in 0..3 {
            t.edit(0);
            let runs = t.settle();
            println!("{turn} {runs:?}");
            // The run that forgets the names of the one before is run once more.
            assert!((1..=2).contains(&runs[0]), "{turn} {runs:?}");
            assert!(runs[1..].iter().all(|&n| n <= 1), "{turn} {runs:?}");
        }
        t.end();
    }
}

/// Someone makes the folder while the run looks there, and removes it. So the run
/// is refused, and the file waits for the next time after three of them. The other
/// worktree gives it no reason to go on.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn refused_runs_with_new_names_wait_in_each_worktree() {
    let mut t = Trees::new(2, IGNORED, 300);
    let (start, mut seen) = (Instant::now(), vec![0; 2]);
    while start.elapsed() < Duration::from_secs(6) {
        assert!(!t.step());
        let runs = t.runs();
        for (n, (root, _)) in t.trees.iter().enumerate() {
            if runs[n] > seen[n] {
                fs::create_dir(root.join("tmp")).unwrap();
                fs::remove_dir(root.join("tmp")).unwrap();
            }
        }
        seen = runs;
    }
    assert_eq!(t.runs(), [3, 3]);
    t.end();
}

/// What one worktree forgets, the result of another can depend on.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_name_that_another_worktree_forgets_leaves_no_old_pass() {
    let mut t = Trees::new(2, MODE, 300);
    fs::write(t.trees[1].0.join("mode"), "0").unwrap();
    t.settle();
    fs::write(t.trees[0].0.join("mode"), "9").unwrap();
    t.settle();
    let tmp = t.trees[1].0.join("tmp");
    fs::create_dir(&tmp).unwrap();
    fs::write(tmp.join("opt-0-299"), "").unwrap();
    t.settle();
    assert_eq!(t.outcome(1), Outcome::Fail);
    t.end();
}

/// A worktree knows the names of its earlier starts only from the store, where
/// they can be those of another one too.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn names_from_before_a_start_go_when_there_is_no_other_worktree() {
    for count in [1, 2] {
        let mut t = Trees::new(count, MODE, 300);
        t.settle();
        t.restart("again");
        fs::write(t.trees[0].0.join("mode"), "9").unwrap();
        t.settle();
        let known = t.repo.read(squeal_daemon::inventory::load).observed;
        let known = squeal_json::to_string(&known.unwrap());
        assert!(known.contains("tmp/opt-9-299"));
        assert_eq!(known.contains("tmp/opt-0-299"), count > 1);
        assert_eq!(known.contains("tmp/opt-1-299"), count > 1);
        t.end();
    }
}
