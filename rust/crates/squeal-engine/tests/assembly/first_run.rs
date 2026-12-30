//! 032-671. A run that read a file no key held is stored under the key that
//! holds it, when nothing it depends on moved since before the run. Otherwise
//! the file runs again, and the connection to its runner stays.
use super::{discovery::busy::now, edit_first::begun, *};

const OWN: &str = "t5.test.mjs";
const MODULE: &str = r#"{"type":"module"}"#;
const MODULE_2: &str = r#"{"type":"module","private":true}"#;

/// What this test read goes to `seen`, a line for each run. It reads before it
/// waits, so what changes meanwhile is news to the engine and not to the run.
fn reader(from: &str) -> String {
    format!(
        "import {{it}} from 'vitest';import fs from 'node:fs';import n from './t5.mjs';
it('t',{{timeout:30000}},async()=>{{let v='none';
try{{v=fs.readFileSync('{from}','utf8')}}catch{{}}
fs.appendFileSync('../seen',n+v+'\\n');fs.writeFileSync('../started','');
while(!fs.existsSync('../done'))await new Promise(r=>setTimeout(r,10));}});"
    )
}

struct Bed {
    t: Scratch,
    e: WorktreeEngine,
    batches: Vec<ResultBatch>,
}

impl Bed {
    /// A clone without any result, whose engine has listed nothing yet
    /// (`first`) or everything. Then one test is edited, and it has read
    /// `from` when this returns.
    fn new(name: &str, first: bool, from: &str) -> Self {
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
            "export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:1}};",
        );
        fs::create_dir(t.0.join("repo/out")).unwrap();
        fs::create_dir(t.0.join("repo/parts")).unwrap();
        for file in ["facts.txt", "other.txt", "out/facts.txt", "parts/one.txt"] {
            t.write(file, "1");
        }
        for n in 0..7 {
            t.write(&format!("t{n}.mjs"), "export default 1;");
            let text = format!("import {{it}} from 'vitest';import './t{n}.mjs';it('t',()=>{{}});");
            t.write(&format!("t{n}.test.mjs"), &text);
        }
        for args in [&["add", "."][..], &["commit", "-qm", "base"]] {
            let mut git = Command::new("git");
            git.args(["-c", "user.name=T", "-c", "user.email=t@example.org"]);
            let git = git.args(args).current_dir(t.0.join("repo"));
            assert!(git.status().unwrap().success());
        }
        let mut reg = t.reg();
        reg.whole_listing = if first { 3 } else { 99 };
        let e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        let mut bed = Self {
            t,
            e,
            batches: vec![],
        };
        if first {
            begun(&mut bed.e);
        } else {
            bed.rest();
        }
        bed.t.write(OWN, &reader(from));
        bed.e.reconcile();
        bed.until(|b| b.t.0.join("started").exists());
        assert_eq!(bed.e.partial_inventory(), first);
        assert!(bed.batches.is_empty());
        bed
    }
    fn step(&mut self) {
        let batch = pump(&mut self.e, now());
        self.batches.extend(batch);
        let c = self.e.control();
        assert_eq!((&c.problem, &c.last_loss), (&None, &None));
    }
    #[track_caller]
    fn until(&mut self, mut done: impl FnMut(&Self) -> bool) {
        let start = Instant::now();
        until(|| {
            self.step();
            let ended = done(self);
            assert!(
                ended || start.elapsed() < Duration::from_secs(11),
                "still waiting in {:?}: {:?}, {:?}",
                self.t.0,
                self.decisions(),
                self.e.status(),
            );
            ended
        });
    }
    fn steps(&mut self, n: usize) {
        for _ in 0..n {
            self.step();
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
    /// The run may end now, and those after it do not wait.
    #[track_caller]
    fn release(&mut self) {
        fs::write(self.t.0.join("done"), "").unwrap();
        self.rest();
    }
    fn decisions(&self) -> Vec<Decision> {
        let files = self.batches.iter().flat_map(|b| &b.files);
        files
            .filter(|f| f.file.path == OWN)
            .map(|f| f.decision)
            .collect()
    }
    fn seen(&self) -> Vec<String> {
        let seen = fs::read_to_string(self.t.0.join("seen")).unwrap();
        seen.lines().map(str::to_owned).collect()
    }
    /// The last result is the one of the key that the file has now.
    #[track_caller]
    fn stands(&self) {
        let files = self.e.status().files;
        let now = files.iter().find(|f| f.file.path == OWN).unwrap();
        assert!(now.current, "{now:?}");
        assert_eq!(now.phase, Some(Phase::Settled));
        let mut files = self.batches.iter().rev().flat_map(|b| &b.files);
        let last = files.find(|f| f.file.path == OWN).unwrap();
        assert_eq!(last.key, now.key);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_read_a_new_file_is_not_run_again() {
    for first in [true, false] {
        // Every test depends on the second one already, by its project.
        // The last one is never there while the test runs (032-784).
        for (from, now, next) in [
            ("facts.txt", "1", "2"),
            ("package.json", MODULE, MODULE_2),
            ("gone.txt", "none", "2"),
        ] {
            let mut b = Bed::new(&format!("once{first}{from}"), first, from);
            let files = b.e.status().files;
            let sent = files.iter().find(|f| f.file.path == OWN).unwrap();
            b.release();
            assert_eq!(b.decisions(), [Decision::Accepted], "{first} {from}");
            assert_eq!(b.seen(), [format!("1{now}")]);
            b.stands();
            // Not under the key it was sent with: the file it read counts now.
            let same = sent.key == b.batches[0].files[0].key;
            assert_eq!(same, now == "none", "{from}");
            b.t.write(from, next);
            b.e.reconcile();
            b.until(|b| b.decisions().len() == 2);
            b.rest();
            assert_eq!(b.seen(), [format!("1{now}"), format!("1{next}")]);
            b.stands();
            b.e.shutdown().unwrap();
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_during_the_run_of_a_first_part_is_run_again() {
    changes(true);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_during_a_later_first_run_is_run_again() {
    changes(false);
}

/// What changes while the first run is under way, after it has read.
fn changes(first: bool) {
    type Case = (&'static str, &'static str, fn(&Bed), &'static str);
    fn put(b: &Bed, file: &str, text: &str) {
        b.t.write(file, text);
    }
    let cases: [Case; 9] = [
        (
            "the test itself",
            "facts.txt",
            |b| put(b, OWN, &(reader("facts.txt") + "//")),
            "11",
        ),
        (
            "another file is read",
            "facts.txt",
            |b| {
                put(b, OWN, &reader("other.txt"));
                put(b, "other.txt", "3");
            },
            "13",
        ),
        (
            "its source",
            "facts.txt",
            |b| put(b, "t5.mjs", "export default 2;"),
            "21",
        ),
        (
            "the new input",
            "facts.txt",
            |b| put(b, "facts.txt", "2"),
            "12",
        ),
        (
            "the new input, and back",
            "facts.txt",
            |b| {
                put(b, "facts.txt", "2");
                put(b, "facts.txt", "1");
            },
            "11",
        ),
        (
            "the new input is gone",
            "facts.txt",
            |b| fs::remove_file(b.t.0.join("repo/facts.txt")).unwrap(),
            "1none",
        ),
        ("it comes", "gone.txt", |b| put(b, "gone.txt", "1"), "11"),
        (
            "it comes and goes",
            "gone.txt",
            |b| {
                put(b, "gone.txt", "1");
                fs::remove_file(b.t.0.join("repo/gone.txt")).unwrap();
            },
            "1none",
        ),
        // Nobody can say what this was before the run.
        ("nothing, ignored", "out/facts.txt", |_| (), "11"),
    ];
    for (n, (what, from, change, last)) in cases.into_iter().enumerate() {
        // The engine learns of it during the run, or only after.
        for late in [false, true] {
            let what = format!("{what}, first part {first}, late {late}");
            let mut b = Bed::new(&format!("again{first}{n}{late}"), first, from);
            change(&b);
            if !late {
                b.e.reconcile();
                b.steps(40);
            }
            fs::write(b.t.0.join("done"), "").unwrap();
            b.until(|b| b.decisions().last() == Some(&Decision::Accepted));
            b.rest();
            let said = b.decisions();
            assert!(said.len() > 1, "{what}: {said:?}");
            let refused = &said[..said.len() - 1];
            assert!(!refused.contains(&Decision::Accepted), "{what}: {said:?}");
            assert_eq!(b.seen().last().unwrap(), last, "{what}");
            b.stands();
            b.e.shutdown().unwrap();
        }
    }
}

/// Two worktrees make the same edit and share what their runs have read. The
/// read that only the other one made has not moved here, so it takes nothing,
/// nor does a folder whose names stood since the run began (032-566). A path
/// that nobody here had looked for before the run does.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_reads_of_another_worktree_take_no_first_run() {
    let read = |path: &str| {
        let (dirs, paths) = match path.strip_suffix('/') {
            Some(dir) => (array![dir], array![]),
            None => (array![], array![path]),
        };
        object! {"observed"=>array![object!{"testFile"=>object!{"project"=>"","path"=>OWN},"paths"=>paths,"directories"=>dirs}]}
    };
    let cases = [
        ("facts.txt", 1),
        ("other.txt", 1),
        ("gone.txt", 2),
        ("parts/", 1),
    ];
    for first in [true, false] {
        for (n, (path, runs)) in cases.into_iter().enumerate() {
            let mut b = Bed::new(&format!("two{first}{n}"), first, "facts.txt");
            until(|| match b.e.merge_shared(Some(&read(path)), &[]) {
                Ok(grown) => grown,
                Err(e) => {
                    assert_eq!(e.kind(), std::io::ErrorKind::WouldBlock);
                    b.step();
                    false
                }
            });
            b.steps(10);
            b.release();
            assert_eq!(
                b.decisions().len(),
                runs,
                "{first} {path}: {:?}",
                b.decisions()
            );
            assert_eq!(b.decisions().last(), Some(&Decision::Accepted));
            b.stands();
            b.e.shutdown().unwrap();
        }
    }
}

/// Until its result is stored, the next engine is told that the run is owed.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_stop_after_the_first_run_owes_it_until_it_is_stored() {
    for stored in [false, true] {
        let mut b = Bed::new(&format!("stop{stored}"), true, "facts.txt");
        fs::write(b.t.0.join("done"), "").unwrap();
        // The new key comes to the writer, or the result does.
        until(|| {
            b.e.step(now(), 1000).unwrap();
            let Some((token, write)) = b.e.pending() else {
                return false;
            };
            let there = match write {
                Write::Inventory(_) => !stored,
                Write::Results(_) => stored,
                Write::Revision(_) | Write::Kept(..) => false,
            };
            if !there || stored {
                b.e.ack(token).unwrap();
            }
            there
        });
        let owed = b.e.handover();
        let files: Vec<_> = owed.claimed.iter().map(|c| c.file.path.as_str()).collect();
        assert_eq!(files, if stored { vec![] } else { vec![OWN] });
        assert!(owed.queued.is_empty(), "{owed:?}");
        b.e.shutdown().unwrap();
    }
}
