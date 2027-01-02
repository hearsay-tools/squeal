//! A day of edits on the engine's own clock.
use super::*;

/// The engine's milliseconds for one of the wall. A test takes the time that
/// this clock gives it, whatever the machine does.
const PACE: u64 = 10;

pub(super) struct Day {
    pub t: Scratch,
    pub e: WorktreeEngine,
    pub now: u64,
    /// How long each test takes.
    takes: fn(usize) -> u64,
    /// The tests that began, with the time of their end.
    begun: Vec<(PathBuf, u64)>,
    /// How many of them began before the day.
    before: usize,
    /// The published lists: whether it was a first part, and its files.
    pub lists: Vec<(bool, Vec<String>)>,
    /// When a result was accepted.
    pub told: Vec<(u64, String)>,
}

/// A test that loads this module and ends when the clock says so.
pub(super) fn held(n: usize, module: &str) -> String {
    format!(
        "import test from 'node:test';import value from './{module}.mjs';import fs from 'node:fs';
test('x',async()=>{{const p=process.env.TMPDIR+'/at-{n:02}-'+process.pid+'-'+Date.now();fs.writeFileSync(p,'');
for(let i=0;i<3000&&!fs.existsSync(p+'.go');++i)await new Promise(r=>setTimeout(r,3));}});"
    )
}

impl Day {
    /// It begins when everything is listed and has run once.
    pub fn begin(t: Scratch, seed: Seed, takes: fn(usize) -> u64) -> Self {
        let mut reg = t.reg();
        reg.incarnation = "restart".into();
        (reg.whole_listing, reg.long_listing) = (3, 5);
        let e = WorktreeEngine::start(reg, seed, 0).unwrap();
        let (begun, lists, told) = Default::default();
        let mut day = Self {
            t,
            e,
            now: 0,
            takes,
            begun,
            before: 0,
            lists,
            told,
        };
        day.until_rest();
        day.lists.clear();
        day.told.clear();
        day.before = day.begun.len();
        day
    }
    fn step(&mut self) {
        self.now += PACE;
        self.e.step(self.now, 1_000 + self.now as i64).unwrap();
        if let Some((token, write)) = self.e.pending() {
            match write {
                Write::Inventory(_) => {
                    let files = self.e.inventory_files().map(|f| f.path).collect();
                    self.lists.push((self.e.partial_inventory(), files));
                }
                Write::Results(r) => {
                    let files = r.files.iter().filter(|f| f.decision == Decision::Accepted);
                    let now = self.now;
                    self.told.extend(files.map(|f| (now, f.file.path.clone())));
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
    #[track_caller]
    pub fn until_or(&mut self, limit: u64, done: impl Fn(&Self) -> bool) {
        while !done(self) {
            assert!(self.now < limit, "{:?} {:?}", self.lists, self.told);
            self.step();
        }
    }
    #[track_caller]
    fn until_rest(&mut self) {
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
    /// How often this test began.
    pub fn runs(&self, n: usize) -> usize {
        let of = |(path, _): &&(PathBuf, u64)| number(path) == Some(n);
        self.begun[self.before..].iter().filter(of).count()
    }
    /// When this test had a result.
    pub fn of(&self, n: usize) -> Vec<u64> {
        let own = self.told.iter().filter(|(_, file)| *file == test(n));
        own.map(|&(at, _)| at).collect()
    }
    /// No test waits any longer, and the keys are those of a fresh engine.
    pub fn end(mut self) {
        self.takes = |_| 0;
        self.begun.iter_mut().for_each(|(_, end)| *end = 0);
        self.until_rest();
        assert_as_fresh(&self.t, self.e);
    }
}

fn number(path: &std::path::Path) -> Option<usize> {
    let name = path.file_name()?.to_str()?;
    let own = path.extension().is_none();
    own.then(|| name.strip_prefix("at-")?.get(..2)?.parse().ok())?
}
