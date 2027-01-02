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
        Self::below(t, "")
    }
    /// In a folder of `data`, which comes with the first name there.
    fn below(t: &Scratch, folder: &str) -> Self {
        let dir = t.0.join("repo/data").join(folder);
        let stop = Arc::new(AtomicBool::new(false));
        let seen = stop.clone();
        let thread = std::thread::spawn(move || {
            for n in 0.. {
                if seen.load(Relaxed) {
                    break;
                }
                let at = dir.join(format!("made-{}.tmp", n % 5));
                if fs::remove_dir_all(&at).is_err() {
                    fs::create_dir_all(&at).unwrap();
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
    /// Nobody can list the folder of `a` now, and who asks for `a` waits for it.
    fn hides(&self) -> bool {
        let view = self.e.status_view();
        let mut files = view.files();
        files.any(|f| f.path == "a.test.mjs" && f.awaits_folder.is_some())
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
    bed.edits(1, 25);
    // It is hidden now. A slow look is no time in which the folder stood still.
    bed.edits(2, 8);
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
    bed.edits(2, 25);
    // An edit that cut a run of others lets them wait for 20 s without one.
    bed.until("the folder is hidden", 40, Bed::hides);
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
    bed.until("the test that lists", 30, |b| b.now("a.test.mjs") == FAIL);
    bed.spoilt = false;
    fs::remove_dir_all(bed.t.0.join("repo/data/bad.tmp")).unwrap();
    // No event tells that an ignored folder went.
    bed.e.reconcile();
    bed.until("the folder as it was", 30, |b| b.now("a.test.mjs") == PASS);
    bed.e.shutdown().unwrap();
}

/// Files and folders that git ignores come one after another, each once the last
/// one is listed. That ends no listing, so each is seen as soon as the first.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn names_that_end_no_listing_are_seen_at_once() {
    let mut bed = Bed::new(false, false);
    let key = |b: &Bed| {
        let files = b.e.status().files;
        let a = files.into_iter().find(|f| f.file.path == "a.test.mjs");
        a.unwrap().key
    };
    for n in 0..8 {
        let (before, new) = (key(&bed), bed.t.0.join(format!("repo/data/new-{n}.tmp")));
        match n % 2 {
            0 => fs::write(new, "").unwrap(),
            _ => fs::create_dir(new).unwrap(),
        }
        // No event tells of an ignored name; a request looks.
        bed.e.reconcile();
        bed.until("it is listed", 8, |b| {
            assert!(!b.hides(), "name {n}");
            b.e.status().ready && key(b) != before
        });
    }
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
    bed.edits(2, 25);
    bed.until("the folder is hidden", 30, Bed::hides);
    drop(writer);
    bed.until("its turn", 8, |b| {
        !b.hides() && !matches!(phase(b), None | Some(Phase::Unknown))
    });
    bed.e.shutdown().unwrap();
}

/// Nobody else runs or edits, so no look comes by itself for half a minute, and
/// no event tells of a name that git ignores (the lane `writer` of `bench/d17`).
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_end_of_the_writing_ends_a_rest_without_an_edit() {
    for folder in ["", "own.tmp"] {
        the_end_ends_a_rest(folder);
    }
}
fn the_end_ends_a_rest(folder: &str) {
    let mut bed = Bed::new(false, false);
    let writer = Writer::below(&bed.t, folder);
    bed.until("its rest", 15, |b| {
        let files = b.e.status().files;
        let a = files.iter().find(|f| f.file.path == "a.test.mjs").unwrap();
        a.phase == Some(Phase::Unknown)
    });
    bed.until("a request can wait for the folder", 15, Bed::hides);
    drop(writer);
    bed.until("its turn", 8, |b| b.now("a.test.mjs") == PASS);
    bed.e.shutdown().unwrap();
}

/// The looks at a hidden folder are no work. What the daemon counts its quiet time
/// by stands still, so the runners close while the program goes on. They come back
/// for the test once it has ended. (Of a name right in the folder comes an event,
/// and each event ends the quiet, as of any folder that a test lists.)
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_runners_close_while_a_folder_is_hidden() {
    let mut bed = Bed::new(false, false);
    let writer = Writer::below(&bed.t, "own.tmp");
    bed.until("the folder is hidden", 30, Bed::hides);
    bed.until("no run", 20, |b| {
        let s = b.e.status();
        s.ready && !s.running
    });
    let marks = |b: &Bed| {
        let view = b.e.status_view();
        let c = view.control();
        (c.revision, view.withdrawals(), c.events)
    };
    // What the runner says after its last run comes within a moment.
    let since = Instant::now();
    bed.until("a moment", 9, |_| since.elapsed().as_secs() >= 3);
    let before = marks(&bed);
    // Longer than the time between two looks.
    bed.until("some looks", 20, |_| since.elapsed().as_secs() >= 8);
    assert_eq!(marks(&bed), before);
    while !bed.e.quiet().unwrap() {
        bed.step();
        assert!(since.elapsed().as_secs() < 20, "it is never quiet");
    }
    let since = Instant::now();
    bed.until("more looks", 20, |b| {
        assert!(b.e.status_view().control().quiet);
        since.elapsed().as_secs() >= 5
    });
    assert!(bed.hides() && bed.e.status().hosts.is_empty());
    drop(writer);
    bed.until("its turn", 15, |b| b.now("a.test.mjs") == PASS);
    bed.e.shutdown().unwrap();
}

/// A name in an ignored folder is news if a test looked for the folder before it
/// was there, and lists it now (032-1385). While `data` is hidden nothing below it
/// is listed. Whenever the name comes, before, as or after `data` can be listed
/// again, it is found long before the regular look.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_comes_below_a_folder_as_it_is_listed_again_is_seen() {
    for after in [None, Some(0), Some(30), Some(120), Some(400)] {
        what_comes_below(after);
    }
}
fn what_comes_below(after: Option<u128>) {
    let mut bed = Bed::new(false, false);
    let body = "if(fs.existsSync('data/deep.tmp')&&\
                fs.readdirSync('data',{recursive:true}).some(n=>n.endsWith('bad')))\
                throw Error('bad')";
    let key = |b: &Bed| {
        let files = b.e.status().files;
        let a = files.into_iter().find(|f| f.file.path == "a.test.mjs");
        a.filter(|a| a.current).map(|a| a.key)
    };
    let passes = |bed: &mut Bed, before| {
        bed.until("it passes", 15, |b| {
            key(b) != before && b.now("a.test.mjs") == PASS && b.e.status().ready
        });
    };
    let before = key(&bed);
    spec(&bed.t, "a.test.mjs", body);
    passes(&mut bed, before);
    let (before, deep) = (key(&bed), bed.t.0.join("repo/data/deep.tmp"));
    fs::create_dir(&deep).unwrap();
    passes(&mut bed, before);
    // No edit, or the background would keep quiet for 20 s.
    let writer = Writer::new(&bed.t);
    bed.until("the folder is hidden", 30, Bed::hides);
    drop(writer);
    if let Some(ms) = after {
        bed.until("it can be listed", 8, |b| !b.hides());
        let since = Instant::now();
        bed.until("a moment", 8, |_| since.elapsed().as_millis() >= ms);
    }
    fs::write(deep.join("bad"), "").unwrap();
    bed.spoilt = true;
    // It can come as the third refused run ends. The test rests then, and only
    // the time of that rest ends it. But the name was seen, as it is no pass.
    let rests = |b: &Bed| {
        let files = b.e.status().files;
        let a = files.iter().find(|f| f.file.path == "a.test.mjs").unwrap();
        b.e.status().ready && !b.hides() && !a.current && a.phase == Some(Phase::Unknown)
    };
    bed.until("its failure, or a rest", 10, |b| {
        b.now("a.test.mjs") == FAIL || rests(b)
    });
    bed.e.shutdown().unwrap();
}

/// Each look for an edit finds the folder moved. Else its test would go on to
/// run beside the edits, and one that cut it would let it wait for 20 s after the
/// last of them.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn edits_hide_a_folder_that_moves() {
    let mut bed = Bed::new(false, false);
    let writer = Writer::new(&bed.t);
    // It has to hold them up for ten seconds.
    let since = Instant::now();
    while !bed.hides() {
        bed.edits(1, 25);
        assert!(since.elapsed().as_secs() < 40, "it is not hidden");
    }
    drop(writer);
    bed.until("its turn", 30, |b| b.now("a.test.mjs") == PASS);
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
