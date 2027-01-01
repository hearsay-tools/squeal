//! 032-1394. A program that writes all the time in a folder that one test lists
//! holds up no other test, however long a look at the files takes. Only the
//! tests that list the folder wait, until it stands still.
use super::scratch::{project, spec};
use super::*;
use std::os::unix::fs::PermissionsExt;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};

/// With the pause of the writer, the folder has moved after each look.
const SLOW_GIT: &str = "#!/bin/sh\n/bin/sleep 0.15\nexec /usr/bin/git \"$@\"\n";
const PAUSE: Duration = Duration::from_millis(100);

/// Until dropped there comes or goes a folder in `data` all the time, which git
/// ignores.
struct Writer(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);
impl Writer {
    fn new(t: &Scratch) -> Self {
        let dir = t.0.join("repo/data");
        let stop = Arc::new(AtomicBool::new(false));
        let seen = stop.clone();
        let thread = std::thread::spawn(move || {
            for n in 0.. {
                if seen.load(Relaxed) {
                    break;
                }
                let at = dir.join(format!("made-{}.tmp", n % 5));
                if fs::remove_dir_all(&at).is_err() {
                    fs::create_dir(&at).unwrap();
                    fs::write(at.join("x.mjs"), n.to_string()).unwrap();
                }
                std::thread::sleep(PAUSE);
            }
        });
        Self(stop, Some(thread))
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
        self.1.take().unwrap().join().unwrap();
    }
}

const PASS: Option<Outcome> = Some(Outcome::Pass);
const FAIL: Option<Outcome> = Some(Outcome::Fail);

struct Bed {
    t: Scratch,
    e: WorktreeEngine,
    clock: Instant,
    /// `a` may have no result that passed from now on.
    spoilt: bool,
}
impl Bed {
    /// `a` lists `data` and wants nothing bad there, `b` says what it is told,
    /// `c` reads a file there that git has, and `d` looks for two that are not
    /// there. Git ignores the first of them.
    fn new(slow_git: bool, first_part: bool) -> Self {
        let t = Scratch::new("busy");
        fs::create_dir(t.0.join("repo/data")).unwrap();
        let bad = "if(fs.readdirSync('data',{recursive:true}).some(n=>n.includes('bad')))\
                   throw Error('bad')";
        project(&t, "*.tmp\nout/\n", &["data/keep.txt"], &["out/old"], bad);
        t.write(
            "vitest.config.mjs",
            "export default {test:{cache:false,include:['*.test.mjs','data/*/*.test.mjs']}};",
        );
        spec(&t, "b.test.mjs", "");
        spec(&t, "c.test.mjs", "read('data/keep.txt','old')");
        let late = "for(const p of ['late.tmp','late.txt'])\
                    if(fs.existsSync('data/'+p))throw Error(p)";
        spec(&t, "d.test.mjs", late);
        for n in 0..12 {
            spec(&t, &format!("more-{n}.test.mjs"), "");
        }
        if slow_git {
            let own = t.0.join("git");
            fs::write(&own, SLOW_GIT).unwrap();
            fs::set_permissions(&own, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut reg = t.reg();
        if first_part {
            (reg.whole_listing, reg.long_listing) = (1, 1);
        }
        let e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
        let clock = Instant::now();
        let mut bed = Self {
            t,
            e,
            clock,
            spoilt: false,
        };
        bed.until("all pass", 40, |b| {
            let s = b.e.status();
            s.files.len() == 16 && s.files.iter().all(|f| f.current) && !s.running
        });
        bed
    }
    fn step(&mut self) {
        let now = self.clock.elapsed().as_millis() as u64;
        let batch = pump(&mut self.e, now);
        let s = self.e.status();
        assert_eq!((&s.last_loss, &s.problem), (&None, &None), "at {now} ms");
        for file in batch.iter().flat_map(|b| &b.files) {
            let passed = file.states.iter().all(|s| s.outcome == Outcome::Pass);
            let saved = file.decision == Decision::Accepted && file.file.path == "a.test.mjs";
            assert!(
                !(self.spoilt && saved && passed),
                "a wrong pass at {now} ms"
            );
        }
    }
    #[track_caller]
    fn until(&mut self, what: &str, seconds: u64, mut done: impl FnMut(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            self.step();
            let waited = start.elapsed();
            assert!(
                waited < Duration::from_secs(seconds),
                "still waiting for {what}: {:?}",
                self.e.status()
            );
            std::thread::sleep(Duration::from_millis(4));
        }
        println!("{what}: {} ms", start.elapsed().as_millis());
    }
    /// What counts for it now.
    fn now(&self, path: &str) -> Option<Outcome> {
        let files = self.e.status().files;
        let file = files.iter().find(|f| f.file.path == path)?;
        let known = file.known.as_ref().filter(|_| file.current)?;
        let failed = known.states.iter().any(|s| s.outcome == Outcome::Fail);
        Some(if failed { Outcome::Fail } else { Outcome::Pass })
    }
    /// The next edits of `b`, each with another answer than the one before.
    fn edits(&mut self, count: usize, seconds: u64) {
        for _ in 0..count {
            let passes = self.now("b.test.mjs") == PASS;
            let (body, want) = match passes {
                true => ("throw Error('b')", FAIL),
                false => ("", PASS),
            };
            spec(&self.t, "b.test.mjs", body);
            self.until("an edit", seconds, |b| b.now("b.test.mjs") == want);
        }
    }
}

fn edits_count_while_a_folder_moves(slow_git: bool, first_part: bool) {
    let mut bed = Bed::new(slow_git, first_part);
    let writer = Writer::new(&bed.t);
    bed.edits(3, 15);
    drop(writer);
    bed.e.shutdown().unwrap();
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_moves_between_the_looks_holds_up_no_other_test() {
    edits_count_while_a_folder_moves(true, false);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_moves_between_the_looks_holds_up_no_first_part() {
    edits_count_while_a_folder_moves(true, true);
}
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_moves_holds_up_no_other_test_with_a_quick_git() {
    edits_count_while_a_folder_moves(false, false);
}

/// What the program does not write is seen there as anywhere else.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_comes_in_a_folder_that_moves_is_seen() {
    let mut bed = Bed::new(false, false);
    let writer = Writer::new(&bed.t);
    bed.edits(2, 15);
    bed.until("the folder is hidden", 15, |b| {
        b.now("a.test.mjs").is_none() && b.e.status().ready && !b.e.status().running
    });
    // A file that git has, and two that were not there.
    bed.t.write("data/keep.txt", "new");
    bed.until("a file of git", 8, |b| b.now("c.test.mjs") == FAIL);
    bed.t.write("data/keep.txt", "old");
    bed.until("and back", 8, |b| b.now("c.test.mjs") == PASS);
    for late in ["late.tmp", "late.txt"] {
        let late = bed.t.0.join("repo/data").join(late);
        fs::write(&late, "").unwrap();
        bed.until("a missing file", 8, |b| b.now("d.test.mjs") == FAIL);
        fs::remove_file(late).unwrap();
        bed.until("gone again", 8, |b| b.now("d.test.mjs") == PASS);
    }
    fs::create_dir(bed.t.0.join("repo/data/new")).unwrap();
    spec(&bed.t, "data/new/e.test.mjs", "");
    bed.until("a new test", 8, |b| b.now("data/new/e.test.mjs") == PASS);
    // `a` would fail now. It has no result until the folder stands still.
    fs::create_dir(bed.t.0.join("repo/data/bad.tmp")).unwrap();
    bed.spoilt = true;
    bed.edits(3, 8);
    assert_eq!(bed.now("a.test.mjs"), None);
    drop(writer);
    // Its refused runs make it rest for 30 s, which ends with the writing.
    bed.until("its turn", 8, |b| {
        let files = b.e.status().files;
        let a = files.iter().find(|f| f.file.path == "a.test.mjs").unwrap();
        b.e.status().ready && a.phase != Some(Phase::Unknown)
    });
    // An edit that cut a run of others lets them wait for 20 s without one.
    bed.until("the test that lists", 30, |b| b.now("a.test.mjs") == FAIL);
    bed.spoilt = false;
    fs::remove_dir_all(bed.t.0.join("repo/data/bad.tmp")).unwrap();
    // No event tells that an ignored folder went.
    bed.e.reconcile();
    bed.until("the folder as it was", 8, |b| b.now("a.test.mjs") == PASS);
    bed.e.shutdown().unwrap();
}

/// Its refused runs let a test rest. Once it can be listed again that is over.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_rests_no_longer_than_the_folder_moves() {
    let mut bed = Bed::new(false, false);
    let body = "fs.readdirSync('data');\
                fs.writeFileSync(`data/${process.hrtime.bigint()}.tmp`,'')";
    spec(&bed.t, "a.test.mjs", body);
    let phase = |b: &Bed| {
        let files = b.e.status().files;
        let a = files.iter().find(|f| f.file.path == "a.test.mjs");
        a.filter(|_| b.e.status().ready).and_then(|a| a.phase)
    };
    bed.until("its rest", 15, |b| phase(b) == Some(Phase::Unknown));
    let writer = Writer::new(&bed.t);
    bed.edits(2, 15);
    drop(writer);
    bed.until("its turn", 8, |b| {
        !matches!(phase(b), None | Some(Phase::Unknown))
    });
    bed.e.shutdown().unwrap();
}

/// 032-1318: what it says is told, however often it writes there.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_writes_all_the_time_where_it_lists_is_heard() {
    let mut bed = Bed::new(false, false);
    let body = "for(let n=0;n<12;n++){fs.writeFileSync(`out/own-${n}.tmp`,'');\
                await new Promise(r=>setTimeout(r,150))}\
                if(fs.readdirSync('out').includes('own-11.tmp'))throw Error('it is')";
    spec(&bed.t, "a.test.mjs", body);
    bed.until("its failure", 15, |b| {
        let files = b.e.status().files;
        let a = files.iter().find(|f| f.file.path == "a.test.mjs").unwrap();
        let states = a.known.iter().flat_map(|k| &k.states);
        states.clone().any(|s| s.outcome == Outcome::Fail)
    });
    bed.e.shutdown().unwrap();
}
