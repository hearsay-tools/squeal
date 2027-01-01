//! A day of edits on the engine's own clock.
use super::*;

/// The engine's milliseconds for one of the wall. A test takes the time that
/// this clock gives it, whatever the machine does.
const PACE: u64 = 10;
pub(super) struct Day {
    pub t: Scratch,
    pub e: WorktreeEngine,
    pub now: u64,
    pub pace: u64,
    file: fn(usize) -> String,
    /// How long each test takes.
    pub takes: fn(usize) -> u64,
    /// The tests that began, with the time of their end.
    begun: Vec<(PathBuf, u64)>,
    /// How many of them began before the day.
    before: usize,
    /// When a list was published, and whether it was a first part.
    pub lists: Vec<(u64, bool, Vec<String>)>,
    /// When a result was accepted, and whether it passed.
    pub told: Vec<(u64, String, bool)>,
}

/// It loads `t05.mjs`, ends when the clock says so, and wants `good` there.
pub(super) fn held(n: usize, good: &str) -> String {
    format!(
        "import test from 'node:test';import value from './t05.mjs';import fs from 'node:fs';
test('x',async()=>{{const p=process.env.TMPDIR+'/at-{n:02}-'+process.pid+'-'+Date.now();fs.writeFileSync(p,'');
for(let i=0;i<3000&&!fs.existsSync(p+'.go');++i)await new Promise(r=>setTimeout(r,3));
if(!({good}))throw Error('value is '+value)}});"
    )
}

impl Day {
    /// Thirteen tests load `t05.mjs`, and `t13.test.mjs` loads its own source.
    pub fn begin(name: &str, takes: fn(usize) -> u64) -> Self {
        Self::among(name, 0, takes)
    }
    /// Beside so many others that load it.
    pub fn among(name: &str, more: usize, takes: fn(usize) -> u64) -> Self {
        let (t, seed) = stopped(&format!("steady-{name}"), 0);
        for n in 0..14 {
            let good = if n == 12 { "value!==2" } else { "true" };
            let text = held(n, good);
            let own = if n == 13 { "./t13.mjs" } else { "./t05.mjs" };
            t.write(&test(n), &text.replace("./t05.mjs", own));
        }
        for n in 0..more {
            let text = "import test from 'node:test';import './t05.mjs';test('x',()=>{});";
            t.write(&format!("more{n:03}.test.mjs"), text);
        }
        Self::of_engine(t, seed, takes, test)
    }
    pub fn of_engine(
        t: Scratch,
        seed: Seed,
        takes: fn(usize) -> u64,
        file: fn(usize) -> String,
    ) -> Self {
        let mut reg = t.reg();
        reg.incarnation = "restart".into();
        (reg.whole_listing, reg.long_listing) = (3, 5);
        let e = WorktreeEngine::start(reg, seed, 0).unwrap();
        let (begun, lists, told) = Default::default();
        let mut day = Self {
            t,
            e,
            now: 0,
            pace: PACE,
            file,
            // None of the two that an edit of the source runs first.
            takes: |n| if n == 12 { 2_000 } else { 0 },
            begun,
            before: 0,
            lists,
            told,
        };
        day.until_rest();
        day.lists.clear();
        day.told.clear();
        day.before = day.begun.len();
        day.takes = takes;
        day
    }
    pub fn step(&mut self) {
        self.now += self.pace;
        self.e.step(self.now, 1_000 + self.now as i64).unwrap();
        if let Some((token, write)) = self.e.pending() {
            match write {
                Write::Inventory(_) => {
                    let mut files: Vec<_> = self.e.inventory_files().map(|f| f.path).collect();
                    files.sort();
                    let part = self.e.partial_inventory();
                    self.lists.push((self.now, part, files));
                }
                Write::Results(r) => {
                    let files = r.files.iter().filter(|f| f.decision == Decision::Accepted);
                    self.told.extend(files.map(|f| {
                        let passed = f.states.iter().all(|s| s.outcome == Outcome::Pass);
                        (self.now, f.file.path.clone(), passed)
                    }));
                }
                Write::Revision(_) | Write::Kept(..) => (),
            }
            self.e.ack(token).unwrap();
        }
        for file in fs::read_dir(self.t.0.join("tmp")).unwrap().flatten() {
            let path = file.path();
            let Some(n) = number(&path) else { continue };
            if self.begun.iter().all(|(p, _)| *p != path) {
                let end = self.now + (self.takes)(n);
                self.begun.push((path, end));
            }
        }
        for (path, end) in &self.begun {
            if *end <= self.now {
                fs::write(path.with_extension("go"), "").unwrap();
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    pub fn until(&mut self, at: u64) {
        while self.now < at {
            self.step();
        }
    }
    #[track_caller]
    pub fn until_rest(&mut self) {
        let start = Instant::now();
        loop {
            self.step();
            let s = self.e.status();
            if s.ready && !s.running && s.files.iter().all(|f| f.phase != Some(Phase::Queued)) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(40), "{s:?}");
        }
    }
    pub fn edit(&mut self, name: &str) {
        edit(&self.t, &mut self.e, name);
    }
    pub fn source(&mut self, value: usize) {
        self.t.write("t05.mjs", &format!("export default {value};"));
        self.e.reconcile();
    }
    pub fn whole(&self) -> Vec<u64> {
        let whole = self.lists.iter().filter(|l| !l.1);
        whole.map(|l| l.0).collect()
    }
    /// How often this test began.
    pub fn runs(&self, n: usize) -> usize {
        let of = |(path, _): &&(PathBuf, u64)| number(path) == Some(n);
        self.begun[self.before..].iter().filter(of).count()
    }
    /// When this test was told, and whether it passed.
    pub fn of(&self, n: usize) -> Vec<(u64, bool)> {
        let own = self
            .told
            .iter()
            .filter(|(_, file, _)| *file == (self.file)(n));
        own.map(|&(at, _, passed)| (at, passed)).collect()
    }
    /// No test waits any longer.
    pub fn open_all(&mut self) {
        self.takes = |_| 0;
        self.begun.iter_mut().for_each(|(_, end)| *end = 0);
    }
    pub fn end(mut self) {
        self.until_rest();
        assert_as_fresh(&self.t, self.e);
    }
}
fn number(path: &std::path::Path) -> Option<usize> {
    let name = path.file_name()?.to_str()?;
    let own = path.extension().is_none();
    own.then(|| name.strip_prefix("at-")?.get(..2)?.parse().ok())?
}
