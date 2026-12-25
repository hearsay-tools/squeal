//! 032-674. An edit made while a test runs can be of a file that no key held
//! before that run. Its next run starts at once, as the work of an edit, and
//! not when nobody has edited anything for two minutes.
use super::{discovery::busy::now, *};

const OWN: &str = "a.test.mjs";
const OTHERS: [&str; 3] = ["b0.test.mjs", "b1.test.mjs", "b2.test.mjs"];

/// The file that only a run knows as an input, and how a test takes it. A read, or for `node:test` an import that nobody can name
/// before the run: that runner's reads are not recorded.
fn found(runner: &str) -> (&'static str, &'static str) {
    if runner == "vitest" {
        ("facts.txt", "fs.readFileSync('facts.txt','utf8')")
    } else {
        (
            "facts.mjs",
            "(await import(['./facts','mjs'].join('.'))).default",
        )
    }
}

fn text(path: &str, n: usize) -> String {
    if path.ends_with(".mjs") {
        format!("export default {n};")
    } else {
        n.to_string()
    }
}

/// It takes both, and then waits while `../gate` is there.
fn slow(runner: &str) -> String {
    let take = found(runner).1;
    format!(
        "import {{it}} from '{runner}';import fs from 'node:fs';import n from './n.mjs';
it('own',{{timeout:60000}},async()=>{{const v=`${{n}}${{{take}}}`;
fs.appendFileSync('../started',v+'\\n');
while(fs.existsSync('../gate'))await new Promise(r=>setTimeout(r,10));
fs.appendFileSync('../ended',v+'\\n');}});"
    )
}

fn git(t: &Scratch, args: &[&str]) {
    let mut git = Command::new("git");
    git.args(["-c", "user.name=T", "-c", "user.email=t@example.org"]);
    let git = git.args(args).current_dir(t.0.join("repo"));
    assert!(git.status().unwrap().success());
}

struct Bed {
    t: Scratch,
    e: WorktreeEngine,
    runner: &'static str,
    batches: Vec<ResultBatch>,
    /// How far the engine's clock is ahead of this one.
    ahead: u64,
}

impl Bed {
    /// Nothing has a result, and nothing is to run before an edit.
    fn new(name: &str, runner: &'static str) -> Self {
        let t = Scratch::new(name);
        let project = if runner == "vitest" {
            super::discovery::install(&t);
            t.write(
                "vitest.config.mjs",
                "export default {test:{cache:false,include:['*.test.mjs'],maxWorkers:1}};",
            );
            ""
        } else {
            r#""nodeTest":[{"name":"app","include":["*.test.mjs"]}],"#
        };
        let config =
            r#""baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}"#.to_owned();
        t.write("squeal.config.json", &format!("{{{project}{config}}}"));
        for path in [found(runner).0, "n.mjs"] {
            t.write(path, &text(path, 1));
        }
        t.write(
            OWN,
            &format!("import {{it}} from '{runner}';it('own',()=>{{}});"),
        );
        for file in OTHERS {
            t.write(file, &other(runner, 0));
        }
        git(&t, &["add", "."]);
        git(&t, &["commit", "-qm", "base"]);
        let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        let mut bed = Self {
            t,
            e,
            runner,
            batches: vec![],
            ahead: 0,
        };
        bed.until(|b| b.e.status().ready);
        bed.gate(true);
        bed.edit(OWN, &slow(runner));
        bed.until(|b| !b.lines("started").is_empty());
        bed
    }
    fn gate(&self, shut: bool) {
        let gate = self.t.0.join("gate");
        if shut {
            fs::write(gate, "").unwrap();
        } else {
            fs::remove_file(gate).unwrap();
        }
    }
    fn edit(&mut self, path: &str, text: &str) {
        self.t.write(path, text);
        self.e.reconcile();
    }
    fn commit(&mut self) {
        git(&self.t, &["commit", "-q", "--allow-empty", "-m", "more"]);
        self.e.reconcile();
    }
    fn lines(&self, name: &str) -> Vec<String> {
        let text = fs::read_to_string(self.t.0.join(name)).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }
    fn step(&mut self) {
        let batch = pump(&mut self.e, now() + self.ahead);
        self.batches.extend(batch);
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
                "still waiting: {:?}, {:?}",
                self.accepted(),
                self.e.status()
            );
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    fn steps(&mut self, ms: u64) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(ms) {
            self.step();
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    fn accepted(&self) -> Vec<&str> {
        let files = self.batches.iter().flat_map(|b| &b.files);
        files
            .filter(|f| f.decision == Decision::Accepted)
            .map(|f| f.file.path.as_str())
            .collect()
    }
}

fn other(runner: &str, n: usize) -> String {
    format!("import {{it}} from '{runner}';it('other {n}',()=>{{}});")
}

fn at_once(runner: &'static str) {
    // The engine learns of the edit during the run, or only after.
    for late in [false, true] {
        let mut b = Bed::new(&format!("once{late}"), runner);
        let path = found(runner).0;
        b.edit(path, &text(path, 2));
        if !late {
            b.steps(300);
        }
        b.gate(false);
        // The engine's clock is the real one: a wait of two minutes fails.
        b.until(|b| b.accepted() == [OWN]);
        assert_eq!(b.lines("ended"), ["11", "12"], "{runner} {late}");
        b.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_vitest_file_overtaken_in_its_first_run_starts_again_at_once() {
    at_once("vitest");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_node_test_file_overtaken_in_its_first_run_starts_again_at_once() {
    at_once("node:test");
}

/// Every 5 s of a minute an edit overtakes the test. Other edited tests still
/// get their results in that time, and it gets its own when the edits stop.
fn a_minute(runner: &'static str) {
    for (path, last) in [(found(runner).0, "113"), ("n.mjs", "131")] {
        let mut b = Bed::new(&format!("minute{last}"), runner);
        for round in 2..14 {
            let open: Vec<_> = b.e.active_tiers().map(|t| t.id).collect();
            b.edit(path, &text(path, round));
            if round == 4 {
                for file in OTHERS {
                    b.edit(file, &other(b.runner, 1));
                }
            }
            b.steps(150);
            // The run that the edit has overtaken ends, and the next begins.
            // The clock must not jump while a stop has its two seconds.
            b.gate(false);
            b.until(|b| !b.e.active_tiers().any(|t| open.contains(&t.id)));
            b.gate(true);
            b.steps(250);
            b.ahead += 4_500;
        }
        for file in OTHERS {
            let got = b.accepted();
            assert!(got.contains(&file), "{runner} {path}: {got:?}");
        }
        b.gate(false);
        b.ahead += 31_000;
        b.until(|b| b.accepted().last() == Some(&OWN) && b.lines("ended").last().unwrap() == last);
        b.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_vitest_file_overtaken_for_a_minute_leaves_the_others_their_turn() {
    a_minute("vitest");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_node_test_file_overtaken_for_a_minute_leaves_the_others_their_turn() {
    a_minute("node:test");
}

/// Somebody commits during a run, and the run ends at any moment of the
/// listing that follows (032-701, 032-704). `step` hears of a listing that
/// names a file twice. The moments are steps and no times: a listing that
/// nothing disturbs says how many it has.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_ends_in_any_step_of_a_listing() {
    const ROUNDS: usize = 40;
    let mut b = Bed::new("anystep", "node:test");
    for round in 1..=ROUNDS {
        let mut steps = 0;
        b.commit();
        while !b.e.status().ready {
            b.step();
            steps += 1;
        }
        b.commit();
        for _ in 0..steps * round / ROUNDS {
            b.step();
        }
        b.gate(false);
        until(|| b.lines("ended").len() == round);
        std::thread::sleep(Duration::from_millis(40));
        b.gate(true);
        b.steps(100);
        b.edit("n.mjs", &text("n.mjs", round + 1));
        b.until(|b| b.lines("started").len() > round);
    }
    b.e.shutdown().unwrap();
}
