//! 032-760. A key that moves although nobody edited anything is not the work
//! of an edit: a test read a file that no key held yet, or another one wrote
//! into an ignored folder that it lists. Such a file runs again in the
//! background and cancels no run there. An edit during the same run does.
use super::{discovery::busy::now, *};

const LISTS: &str = "lists.test.mjs";
const READS: &str = "reads.test.mjs";
const OTHER: &str = "other.test.mjs";

/// Another name in the folder makes this one fail in the end. The run stands
/// still here until `../done`, and `../listed` has one more dot.
const LIST: &str = "const names=fs.readdirSync('out');fs.appendFileSync('../listed','.');
while(!fs.existsSync('../done'))await new Promise(r=>setTimeout(r,10));
expect(names).not.toContain('bad');expect(n).toBe(1);";

fn other(name: &str, does: &str) -> String {
    format!(
        "import {{it,expect}} from 'vitest';import fs from 'node:fs';import n from './{name}.mjs';
it('{name}',{{timeout:30000}},async()=>{{fs.appendFileSync('../ran','{name}'+n+'\\n');{does}}});"
    )
}

struct Bed {
    t: Scratch,
    e: WorktreeEngine,
    batches: Vec<ResultBatch>,
}

impl Bed {
    /// Nothing has a result. All three files are in one run in the background,
    /// and `lists` has read what it reads.
    fn new(name: &str) -> Self {
        let t = Scratch::new(name);
        fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
        super::discovery::install(&t);
        t.write(".gitignore", "node_modules/\nout/\n");
        t.write(
            "squeal.config.json",
            r#"{"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
        );
        t.write(
            "vitest.config.mjs",
            "export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:1,fileParallelism:false}};",
        );
        fs::create_dir(t.0.join("repo/out")).unwrap();
        for (path, text) in [
            (LISTS, other("lists", LIST)),
            (READS, other("reads", "fs.readFileSync('facts.txt')")),
            (OTHER, other("other", "expect(n).toBe(1)")),
        ] {
            t.write(path, &text);
        }
        for source in ["lists.mjs", "reads.mjs", "other.mjs"] {
            t.write(source, "export default 1;");
        }
        t.write("facts.txt", "1");
        t.write("out/env", "1");
        let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let mut b = Self {
            t,
            e,
            batches: vec![],
        };
        // As when another worktree has run them: what they read is known.
        let known = |file: &str, paths, directories| {
            object! {"testFile"=>object!{"project"=>"","path"=>file},"paths"=>paths,"directories"=>directories}
        };
        let known = object! {"observed"=>array![
            known(LISTS, array!["out/env"], array!["out"]),
            known(READS, array![], array![])
        ]};
        until(|| match b.e.merge_shared(Some(&known), &[]) {
            Ok(grown) => grown,
            Err(e) => {
                assert_eq!(e.kind(), std::io::ErrorKind::WouldBlock);
                b.step();
                false
            }
        });
        b.rest();
        let files: Vec<_> = b.e.status().files.into_iter().map(|f| f.file).collect();
        assert_eq!(files.len(), 3);
        b.e.request_backlog(&files).unwrap();
        b.until(|b| b.t.0.join("listed").exists());
        assert_eq!(b.e.active_tier().unwrap().files.len(), 3);
        b
    }
    fn step(&mut self) {
        self.batches.extend(pump(&mut self.e, now()));
        let c = self.e.control();
        assert_eq!((&c.problem, &c.last_loss), (&None, &None));
    }
    #[track_caller]
    fn until(&mut self, mut done: impl FnMut(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            self.step();
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "still waiting: {:?}, {:?}, {:?}",
                self.ran(),
                self.ends(),
                self.e.status(),
            );
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    #[track_caller]
    fn rest(&mut self) {
        self.until(|b| {
            let s = b.e.status();
            s.ready && !s.running && s.files.iter().all(|f| f.phase != Some(Phase::Queued))
        });
    }
    /// The engine looks at everything again and decides.
    #[track_caller]
    fn look(&mut self) {
        self.e.reconcile();
        self.step();
        self.until(|b| b.e.status().ready || !b.ends().is_empty());
        for _ in 0..40 {
            self.step();
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    fn release(&self) {
        fs::write(self.t.0.join("done"), "").unwrap();
    }
    fn key(&self, path: &str) -> String {
        let files = self.e.status().files;
        let mut files = files.into_iter().filter(|f| f.file.path == path);
        files.next().unwrap().key
    }
    fn ran(&self) -> Vec<String> {
        let ran = fs::read_to_string(self.t.0.join("ran")).unwrap_or_default();
        ran.lines().map(str::to_owned).collect()
    }
    /// How each run ended, and its files.
    fn ends(&self) -> Vec<(End, Vec<&str>)> {
        let mut ends = vec![];
        for b in &self.batches {
            let names = b
                .files
                .iter()
                .map(|f| f.file.path.split('.').next().unwrap());
            ends.push((b.end, names.collect()));
        }
        ends
    }
    /// Every file has the result of its key, and this is the one of `lists`.
    #[track_caller]
    fn stands(&self, outcome: Outcome) {
        let files = self.e.status().files;
        assert!(files.iter().all(|f| f.current), "{files:?}");
        let lists = files.iter().find(|f| f.file.path == LISTS).unwrap();
        let known = lists.known.as_ref().unwrap();
        let failed = known.states.iter().any(|s| s.outcome == Outcome::Fail);
        assert_eq!(failed, outcome == Outcome::Fail, "{known:?}");
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_key_that_moved_by_itself_cancels_no_run() {
    for (name, outcome) in [("new", Outcome::Pass), ("bad", Outcome::Fail)] {
        let mut b = Bed::new(&format!("itself-{name}"));
        let (before, revision) = (b.key(LISTS), b.e.status().revision);
        // As a test does that runs meanwhile.
        b.t.write(&format!("out/{name}"), "");
        b.look();
        assert_ne!(b.key(LISTS), before, "the folder has one more file");
        assert_eq!(b.e.status().revision, revision, "nobody edited anything");
        assert_eq!(b.ends(), []);
        b.release();
        b.rest();
        // Its result does not count, so it runs again. The others do not.
        let ends = b.ends();
        assert_eq!(ends.len(), 2, "{ends:?}");
        assert_eq!((ends[0].0, ends[0].1.len()), (End::Completed, 3));
        assert_eq!(ends[1], (End::Completed, vec!["lists"]));
        b.stands(outcome);
        b.e.shutdown().unwrap();
    }
}

/// When a test writes another file into the folder that `lists` lists.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Scratched {
    Never,
    BeforeTheEdit,
    WithTheEdit,
    AfterTheEdit,
    /// Then the first run of the edit does not count for `lists`.
    DuringItsRun,
}

/// The opposite: `path` is edited during the run, also when the same test has
/// moved by itself. The run is cancelled, `first` has the next one, and its
/// failure is told.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_during_the_run_cancels_it_and_goes_first() {
    use Scratched::*;
    for (path, first) in [("other.mjs", "other"), ("lists.mjs", "lists")] {
        for scratched in [
            Never,
            BeforeTheEdit,
            WithTheEdit,
            AfterTheEdit,
            DuringItsRun,
        ] {
            let what = format!("{path}, {scratched:?}");
            let mut b = Bed::new(&format!("edit-{first}-{scratched:?}"));
            let make = |b: &Bed| b.t.write("out/new", "");
            if scratched == BeforeTheEdit {
                make(&b);
                b.look();
                assert_eq!(b.ends(), [], "{what}");
            }
            if scratched == WithTheEdit {
                make(&b);
            }
            b.t.write(path, "export default 2;");
            if scratched == AfterTheEdit {
                b.e.reconcile();
                b.until(|b| b.e.status().revision > 0);
                make(&b);
            }
            b.look();
            b.until(|b| !b.ends().is_empty());
            assert_eq!(b.ends()[0].0, End::Cancelled, "{what}");
            if scratched == DuringItsRun {
                // The next run can stand there already. The first one had one
                // dot, and it has ended.
                b.until(|b| fs::read(b.t.0.join("listed")).unwrap().len() > 1);
                make(&b);
                b.look();
            }
            b.release();
            let told = |b: &Bed| {
                let files = b.batches[1..].iter().flat_map(|b| &b.files);
                let mut files = files.filter(|f| f.file.path.starts_with(first));
                files.any(|f| {
                    f.decision == Decision::Accepted
                        && f.states.iter().any(|s| s.outcome == Outcome::Fail)
                })
            };
            b.until(told);
            // The rest fills up its runs, and has none before it.
            for (end, files) in &b.ends()[1..] {
                assert_eq!((*end, files[0]), (End::Completed, first), "{what}");
            }
            b.e.shutdown().unwrap();
        }
    }
}

/// Git ignores a file like `.env`, but a key names it once a test has read it.
/// A person edits such a file too.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_of_an_ignored_file_that_a_test_reads_is_an_edit() {
    let mut b = Bed::new("ignored-read");
    let (before, revision) = (b.key(LISTS), b.e.status().revision);
    b.t.write("out/env", "2");
    b.look();
    assert_ne!(b.key(LISTS), before);
    assert_ne!(b.e.status().revision, revision);
    b.until(|b| !b.ends().is_empty());
    assert_eq!(b.ends()[0].0, End::Cancelled);
    b.release();
    b.until(|b| b.ends().len() > 1);
    assert_eq!(b.ends()[1].1[0], "lists");
    b.e.shutdown().unwrap();
}
