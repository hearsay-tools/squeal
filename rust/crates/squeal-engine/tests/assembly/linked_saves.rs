//! 032-613: something saves in a linked folder again and again, as `tsc --watch`
//! does, or the tests write there themselves. The clock is a script, and each
//! run lasts as long as the script says.
use super::linked_folders::{npm, package, write};
use super::linked_modules::node_test;
use super::*;
use Outcome::{Fail, Pass};
use squeal_engine::{assembly::FileStatus, outcomes::Decision};

/// It says that it has loaded its package, and ends when it may.
pub(super) const TEST: &str = "import fs from 'node:fs';import test from 'node:test';import n from 'dep';\
    test('works',async()=>{fs.writeFileSync('../loaded','');\
    while(!fs.existsSync('../go'))await new Promise(r=>setTimeout(r,3));fs.rmSync('../go');if(n!==1)throw Error('wrong')})";
const OTHER: &str = "import test from 'node:test';test('works',()=>{});";
pub(super) const RIGHT: &str = "export default 1;";
/// Where the script is. Seconds.
pub(super) enum At {
    /// The number of the run, from 1, and its age.
    During(usize, f64),
    /// The runs until now, and the time since the last one.
    Between(usize, f64),
}
pub(super) use At::{Between, During};

/// One worktree and what happens in it. Times in seconds.
pub(super) struct Session {
    pub root: PathBuf,
    pub e: WorktreeEngine,
    /// Shared with the others of the same daemon.
    pub now: f64,
    /// Seconds from one look at it to the next, while no run is open.
    pub tick: f64,
    lasts: f64,
    /// When each run of the test began and ended.
    pub runs: Vec<(f64, f64)>,
    pub refused: usize,
    /// The other test's.
    pub refused_other: usize,
    /// When the last save was, and if a run has loaded it.
    pub saved: f64,
    saves: usize,
}

impl Session {
    pub fn new(t: &Scratch, index: &str, lasts: f64) -> Self {
        package(&t.0.join("dep"), "dep", index);
        npm(&t.0.join("repo"), "dep");
        for (name, text) in [("a.test.mjs", TEST), ("b.test.mjs", OTHER)] {
            // Beside a Vitest config, the same with Vitest.
            if t.0.join("repo/vitest.config.mjs").exists() {
                let text = text.replace(
                    "import test from 'node:test'",
                    "import {test} from 'vitest'",
                );
                t.write(&name.replace("test", "spec"), &text);
            } else {
                t.write(name, text);
            }
        }
        Self::start(t, t.reg(), Seed::default(), 0.0, lasts)
    }
    pub fn start(t: &Scratch, reg: Registration, seed: Seed, now: f64, lasts: f64) -> Self {
        Self {
            root: t.0.clone(),
            e: WorktreeEngine::start(reg, seed, (now * 1000.0) as u64).unwrap(),
            now,
            tick: 1.0,
            lasts,
            runs: vec![],
            refused: 0,
            refused_other: 0,
            saved: f64::MIN,
            saves: 0,
        }
    }
    pub fn save(&mut self, file: &str, text: &str) {
        self.saves += 1;
        write(&self.root.join("dep").join(file), text);
        self.saved = self.now;
    }
    pub fn a(&self) -> Option<FileStatus> {
        let mut files = self.e.status().files.into_iter();
        files.find(|f| f.file.path.starts_with('a'))
    }
    /// What status says of the test now, None while it says nothing.
    pub fn says(&self) -> Option<Outcome> {
        let a = self.a()?;
        // While it rests, its last state stands, whatever its key is.
        let told = a.current || a.phase == Some(squeal_scheduler::Phase::Unknown);
        a.known.filter(|_| told).map(|k| k.states[0].outcome)
    }
    pub fn key(&self) -> String {
        self.a().unwrap().key
    }
    pub fn why(&self) -> String {
        let states = self
            .a()
            .and_then(|a| a.known)
            .map(|k| k.states)
            .unwrap_or_default();
        let summary = states.first().and_then(|s| s.summary.as_ref());
        summary
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
    fn pump(&mut self) {
        if let Some(batch) = pump(&mut self.e, (self.now * 1000.0) as u64) {
            for file in &batch.files {
                let refused = matches!(file.decision, Decision::Stale | Decision::Unstable);
                match file.file.path.starts_with('a') {
                    true => self.refused += usize::from(refused),
                    false => self.refused_other += usize::from(refused),
                }
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    /// Until nothing moves any more at this moment.
    fn settle(&mut self) {
        let start = Instant::now();
        let mut still = 0;
        while still < 12 && !self.is_loaded() {
            self.pump();
            let c = self.e.control();
            still = if c.ready && !c.running { still + 1 } else { 0 };
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "{:?}",
                self.e.status()
            );
        }
    }
    fn is_loaded(&self) -> bool {
        self.root.join("loaded").exists()
    }
    /// One second, or the whole run if one begins.
    pub fn second(&mut self, script: &mut dyn FnMut(&mut Self, At)) {
        self.settle();
        if self.is_loaded() {
            let (began, n) = (self.now, self.runs.len() + 1);
            while self.now < began + self.lasts {
                self.now += 0.5;
                script(self, During(n, self.now - began));
                self.pump();
            }
            // The test takes `go` away. The next run can begin at once.
            fs::remove_file(self.root.join("loaded")).unwrap();
            fs::write(self.root.join("go"), "").unwrap();
            let start = Instant::now();
            while self.e.control().running && !self.is_loaded() {
                self.pump();
                assert!(start.elapsed() < Duration::from_secs(20));
            }
            self.runs.push((began, self.now));
        } else {
            self.now += self.tick;
            let since = self.runs.last().map_or(self.now, |r| self.now - r.1);
            script(self, Between(self.runs.len(), since));
        }
    }
    /// Seconds until status says so.
    #[track_caller]
    pub fn until(&mut self, wanted: Outcome, most: f64) -> f64 {
        let began = self.now;
        while self.says() != Some(wanted) || self.e.control().running {
            self.second(&mut |_, _| ());
            let took = self.now - began;
            assert!(
                took <= most,
                "{took} s, {} runs, {}",
                self.runs.len(),
                self.why()
            );
        }
        self.now - began
    }
    /// The runs in the next so many seconds.
    pub fn quiet(&mut self, seconds: f64) -> usize {
        let (end, before) = (self.now + seconds, self.runs.len());
        while self.now < end {
            self.second(&mut |_, _| ());
        }
        self.runs.len() - before
    }
}

/// `tsc --watch` with a save every `every` seconds for ten minutes. The last
/// one breaks the package.
fn session(name: &str, every: (f64, f64), lasts: f64, most: f64) {
    let t = node_test(name);
    let mut s = Session::new(&t, RIGHT, lasts);
    s.until(Pass, 120.0);
    let end = s.now + 600.0;
    let mut seed = 7_u64;
    let mut pause = move || {
        seed = (seed * 1_103_515_245 + 12_345) % 2_147_483_648;
        (every.0 + (every.1 - every.0) * seed as f64 / 2_147_483_648.0).round()
    };
    let mut next = s.now + pause();
    let mut last = false;
    let mut save = |s: &mut Session| {
        while s.now >= next && !last {
            next += pause();
            last = next >= end;
            let text = if last { "export default 2;" } else { RIGHT };
            let text = format!("{text}//{}", s.saves);
            s.save("index.js", &text);
        }
        last
    };
    while !save(&mut s) {
        s.second(&mut |s, at| {
            save(s);
            if matches!(at, During(..)) {
                return;
            }
            // A look is at most 30 seconds old, and the first run after it.
            let old = s.says() == Some(Pass) && s.now - s.saved > 31.0;
            let seen = s.runs.last().is_some_and(|r| r.0 >= s.saved);
            assert!(!old || seen, "a pass for what was there before the save");
        });
    }
    let saved = s.saved;
    s.until(Fail, 1_500.0);
    let took = s.now - saved;
    println!(
        "{name}: {} runs, right {took} s after the last save",
        s.runs.len()
    );
    assert!(took <= most, "{took}");
    assert_eq!(s.refused_other, 0);
    // And back, now that nobody saves any more.
    s.save("index.js", RIGHT);
    let took = s.until(Pass, 40.0 + lasts);
    println!("{name}: {took} s for one more save");
    s.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn saves_of_5_to_40_s_and_a_test_of_30_s() {
    session("saves-a", (5.0, 40.0), 30.0, 330.0);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn saves_of_2_to_10_s_and_a_test_of_5_s() {
    session("saves-b", (2.0, 10.0), 5.0, 330.0);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn saves_of_2_to_10_s_and_a_test_of_12_s() {
    session("saves-c", (2.0, 10.0), 12.0, 330.0);
}

/// Saves in the middle of runs 1 to 5, the last of them as if it were the
/// second one after a pause in which only a run changed the file.
fn aimed(name: &str, during: Option<f64>, after: f64) {
    let t = node_test(name);
    let mut s = Session::new(&t, RIGHT, 5.0);
    let broken = "export default 2;";
    let mut done = false;
    while !done {
        s.second(&mut |s, at| match (at, during) {
            (During(5, age), Some(at)) if age == at => {
                s.save("index.js", broken);
                done = true;
            }
            (During(5, _), Some(_)) => (),
            (During(1..=5, 2.5), _) => {
                let text = format!("{RIGHT}//{}", s.saves);
                s.save("index.js", &text);
            }
            (Between(5, since), None) if since == after => {
                s.save("index.js", broken);
                done = true;
            }
            _ => (),
        });
        assert!(s.runs.len() < 7 && s.now < 1_000.0, "{:?}", s.runs);
    }
    let saved = s.saved;
    s.until(Fail, 400.0);
    println!("{name}: right {} s after the last save", s.now - saved);
    s.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_last_save_is_in_the_last_second_of_the_second_run_after_a_pause() {
    aimed("aimed-in", Some(4.5), 0.0);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_last_save_is_between_that_run_and_the_next_look() {
    aimed("aimed-1", None, 1.0);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_last_save_is_long_after_that_run() {
    aimed("aimed-20", None, 20.0);
}

/// Twice: an edit here starts a run, and the package is saved in each of the
/// next three. Then nobody writes, and one save breaks the package.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_save_after_two_bursts_of_three_is_seen() {
    let t = node_test("saves-bursts");
    let mut s = Session::new(&t, RIGHT, 5.0);
    s.until(Pass, 120.0);
    for burst in 0..2 {
        t.write("a.test.mjs", &format!("{TEST}//{burst}"));
        let first = s.runs.len() + 1;
        while s.runs.len() < first + 2 {
            s.second(&mut |s, at| {
                if matches!(at, During(n, 2.5) if n < first + 3) {
                    let text = format!("{RIGHT}//{}", s.saves);
                    s.save("index.js", &text);
                }
            });
        }
        s.until(Pass, 80.0);
    }
    s.quiet(60.0);
    s.save("index.js", "export default 2;");
    s.until(Fail, 40.0);
    s.e.shutdown().unwrap();
}
