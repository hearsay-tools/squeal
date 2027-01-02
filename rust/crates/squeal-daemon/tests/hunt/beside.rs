//! Somebody writes in ignored folders before, during and after a step
//! (`HUNT_BESIDE=1`, 032-1401). What the step did is then told beside names that
//! say nothing, and the hunt compares before it asks for a look at everything.
use super::{
    Hunt,
    world::{self, put, test},
};
use crate::random::Random;
use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// The watch tells of each change of these.
pub const TOLD: &[&str] = &["edit", "build", "new-source", "new-file", "deleted-file"];
/// Git ignores all of these. No test lists this one.
const UNLISTED: &str = ".build/scratch";
/// The watch tells of this name, as the test reads it.
pub const READ: &str = ".build/beside/kept";
const READER: &str = "beside.test.mjs";
/// News wait for 500 ms at most, and a look follows.
const DUE: Duration = Duration::from_millis(900);
/// A look at everything comes each 30 s.
const SOON: Duration = Duration::from_secs(8);

pub fn asked() -> bool {
    std::env::var("HUNT_BESIDE").is_ok_and(|v| v == "1")
}

pub fn create(root: &Path) {
    let reads = format!("even(fs.readFileSync('{READ}','utf8'))");
    put(
        root,
        READER,
        &test(&format!("test('t',()=>{{{reads}}});\n")),
    );
}

/// Git carries it into no other worktree.
pub fn ignored(root: &Path) {
    put(root, READ, "2");
}

pub struct Writer {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
    second: mpsc::Receiver<()>,
    asked: u64,
}

/// What the test reads is there before and after, with the same bytes.
fn write(root: &Path, count: usize) {
    let new = root.join(".build/beside-new");
    fs::write(&new, "2").unwrap();
    fs::rename(&new, root.join(READ)).unwrap();
    if count.is_multiple_of(8) {
        let folder = root.join(UNLISTED).join(format!("s-{count}"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("file"), "2").unwrap();
        fs::remove_dir_all(folder).unwrap();
    }
}

impl Hunt {
    pub fn write_beside(&mut self, at: usize, r: &mut Random) -> Writer {
        let root = self.root(at);
        let stop = Arc::new(AtomicBool::new(false));
        let ends = stop.clone();
        // With 5 something is always on its way, so that each look asks git.
        let pause = r.of(&[5, 180, 260]);
        let asked = self.trees[at].engine().git_looks();
        let (wrote, second) = mpsc::channel();
        let thread = thread::spawn(move || {
            let mut count = 0;
            while !ends.load(Relaxed) {
                write(&root, count);
                count += 1;
                if count == 2 {
                    wrote.send(()).unwrap();
                }
                thread::sleep(Duration::from_millis(pause));
            }
        });
        self.turns_for(at, Duration::from_millis(200 + r.below(500) as u64));
        Writer {
            stop,
            thread,
            second,
            asked,
        }
    }

    fn turns_for(&mut self, at: usize, time: Duration) {
        let begun = Instant::now();
        while begun.elapsed() < time {
            self.trees[at].turn();
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// Nobody asks for a look at everything.
    pub fn compare_told(&mut self, at: usize, writer: Writer, r: &mut Random) {
        self.turns_for(at, Duration::from_millis(r.below(900) as u64));
        // The two random waits together can be shorter than the pause between writes.
        let second = writer.second.recv_timeout(SOON);
        writer.stop.store(true, Relaxed);
        writer.thread.join().unwrap();
        second.expect("the writer did not finish its second write");
        self.turns_for(at, DUE);
        let files = world::truth(&self.root(at)).len();
        // `settle` lets hours pass if it waits, and then there is a look at everything.
        let begun = Instant::now();
        while self.trees[at].engine().status().files.len() != files {
            if begun.elapsed() > SOON {
                self.found("MISSED FILE", "after the news alone");
            }
            self.turns_for(at, Duration::from_millis(20));
        }
        let whole = self.trees[at].settle(files);
        let asked = self.trees[at].engine().git_looks() - writer.asked;
        *(self.counts)
            .entry("git status beside a writer".into())
            .or_default() += asked as usize;
        self.count("compared after the news alone");
        self.check(at, "after the news alone", whole);
    }
}
