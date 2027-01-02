//! 032-762. A test that writes into a folder disturbs each look at the disk
//! that reads it. That costs no other file its run, its runner or its place
//! in the list, and holds nothing up. Only a test that lists the folder waits.
use super::scratch::{paused, start};
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};

/// Longer than the engine tried again before it dropped everything (4.5 s).
const LONG: u64 = 6_000;

/// Between two files. At 100 us more events came in a pause of the engine (1 s)
/// than the system's queue holds (16,384), on macOS and once in 40 on Linux.
/// That is a loss and another matter.
const PAUSE: Duration = Duration::from_micros(if cfg!(target_os = "macos") {
    1_000
} else {
    250
});

/// Until dropped there is another ignored file in `data` all the time, or a
/// folder that somebody can be about to list. `data` has so many names that it
/// moves while it is read.
struct Writer(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);
impl Writer {
    fn new(t: &Scratch, folders: bool) -> Self {
        let dir = t.0.join("repo/data");
        let stop = Arc::new(AtomicBool::new(false));
        let seen = stop.clone();
        let thread = std::thread::spawn(move || {
            for n in 1.. {
                let [old, new] = [n - 1, n].map(|n| dir.join(format!("made-{n}.tmp")));
                if folders {
                    fs::create_dir(new).unwrap();
                    let _ = fs::remove_dir(old);
                } else {
                    fs::write(new, "").unwrap();
                    let _ = fs::remove_file(old);
                }
                if seen.load(Relaxed) {
                    break;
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

struct Bed {
    t: Scratch,
    e: WorktreeEngine,
    clock: Instant,
    batches: Vec<ResultBatch>,
}
impl Bed {
    /// `a` waits at the gate with `body` before it.
    fn new(name: &str, body: &str) -> Self {
        let t = Scratch::new(name);
        for path in ["b.mjs", "data/keep.txt"] {
            fs::create_dir_all(t.0.join("repo/data")).unwrap();
            t.write(path, "export default 1;");
        }
        for n in 0..3000 {
            t.write(&format!("data/old-{n}.tmp"), "");
        }
        t.write(
            "b.test.mjs",
            "import {it,expect} from 'vitest';import b from './b.mjs';it('b',()=>expect(b).toBe(1));",
        );
        let body = format!("{body};await pause();");
        let e = start(&t, "*.tmp\n", &[], &[], &body);
        Self {
            t,
            e,
            clock: Instant::now(),
            batches: vec![],
        }
    }
    fn ms(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }
    fn step(&mut self) {
        let now = self.ms();
        self.batches.extend(pump(&mut self.e, now));
        let s = self.e.status();
        let loss = s.last_loss.filter(|_| !self.dropped());
        assert_eq!((loss, s.problem), (None, None), "at {now} ms");
    }
    /// A Mac under load drops news of files and says so. The engine then looks
    /// at everything and repeats the run by itself, with new runners.
    fn dropped(&self) -> bool {
        cfg!(target_os = "macos") && self.e.status().last_loss.as_deref() == Some("watch: Dropped")
    }
    #[track_caller]
    fn until(&mut self, mut done: impl FnMut(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            self.step();
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "still waiting: {:?}, {:?}, {:?}",
                self.last("a.test.mjs"),
                self.last("b.test.mjs"),
                self.e.status()
            );
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    /// The last decision about a file, and what its test said.
    fn last(&self, path: &str) -> Option<(Decision, Option<Outcome>)> {
        let files = self.batches.iter().rev().flat_map(|b| &b.files);
        let mut files = files.filter(|f| f.file.path == path);
        files.next().map(|f| {
            let failed = f.states.iter().find(|s| s.outcome == Outcome::Fail);
            (f.decision, failed.or(f.states.first()).map(|s| s.outcome))
        })
    }
    fn open(&self) {
        fs::remove_file(self.t.0.join("gate")).unwrap();
    }
}

const GOOD: Option<(Decision, Option<Outcome>)> = Some((Decision::Accepted, Some(Outcome::Pass)));
const BAD: Option<(Decision, Option<Outcome>)> = Some((Decision::Accepted, Some(Outcome::Fail)));

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_folder_that_moves_all_the_time_costs_no_run_and_no_runner() {
    let mut b = Bed::new("moving", "");
    b.t.write("../gate", "");
    paused(&b.t, &mut b.e);
    b.clock = Instant::now();
    let (run, hosts) = (b.e.active_tier().unwrap().id, b.e.status().hosts);
    let writer = Writer::new(&b.t, false);
    b.e.reconcile();
    b.until(|b| b.ms() > LONG);
    assert!(b.dropped() || b.e.active_tier().is_some_and(|t| t.id == run));
    // It is looked at once more, and then the look goes on without it.
    b.open();
    b.until(|b| b.last("a.test.mjs") == GOOD && b.last("b.test.mjs") == GOOD);
    assert!(b.dropped() || b.batches.len() == 1);
    // An edit is seen, runs and is told meanwhile.
    b.t.write("b.mjs", "export default 2;");
    b.until(|b| b.last("b.test.mjs") == BAD);
    assert!(b.dropped() || b.e.status().hosts == hosts);
    // A hook that compares the inputs gets its answer: mostly that they stand.
    let mut answers = [0, 0];
    while answers[0] + answers[1] < 30 {
        b.step();
        // No input stands until the whole look after a loss has ended.
        b.until(|b| !b.dropped() || b.e.control().ready);
        let end = Instant::now() + Duration::from_millis(500);
        let answer = match b.e.poll_confirm_inputs(1_000, end) {
            // A slow Mac now and then needs longer. That hook has no answer.
            Err(e) if cfg!(target_os = "macos") && e.kind() == std::io::ErrorKind::TimedOut => {
                Some(false)
            }
            answer => answer.unwrap(),
        };
        if let Some(stands) = answer {
            answers[usize::from(stands)] += 1;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(answers[1] > answers[0], "{answers:?}");
    drop(writer);
    b.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn only_the_test_that_lists_a_moving_folder_waits() {
    for below in [false, true] {
        let lists = format!(
            "if(!fs.readdirSync('data',{{recursive:{below}}}).includes('keep.txt'))throw Error('empty')"
        );
        let mut b = Bed::new(&format!("moving-listed-{below}"), &lists);
        let writer = Writer::new(&b.t, below);
        for n in 2..6 {
            b.until(|b| matches!(b.last("b.test.mjs"), GOOD | BAD));
            let other = |r: &ResultBatch| r.files.iter().all(|f| f.file.path != "b.test.mjs");
            b.batches.retain(other);
            b.t.write("b.mjs", &format!("export default {n};"));
            b.until(|b| b.last("b.test.mjs") == BAD);
        }
        b.until(|b| b.last("a.test.mjs").is_some());
        let whole = b.last("a.test.mjs") == GOOD;
        assert!(!whole, "a result of a listing that nobody has read whole");
        drop(writer);
        // It rests after some runs that did not count.
        b.clock -= Duration::from_secs(700);
        b.until(|b| b.last("a.test.mjs") == GOOD);
        b.e.shutdown().unwrap();
    }
}
