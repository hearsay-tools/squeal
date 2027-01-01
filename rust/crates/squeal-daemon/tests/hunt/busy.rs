//! Somebody makes and removes a folder all the time that a test asks for
//! (`HUNT_BUSY=1`, 032-1401), as tests do that share a folder for their projects.
//! So nearly each run ends while the watch has news. Before a step something
//! runs, and after it the hunt compares what the news alone led to, before it
//! asks for a look at everything. Its engine takes its turns as slowly as in a large
//! project: else a run hardly ends in the very turn that reads the news.
use super::{
    Hunt,
    world::{self, put, test},
};
use crate::random::Random;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// It is there for an instant, and only its own test can meet it.
const NAME: &str = ".build/busy/tmp";
pub const READER: &str = "busy.test.mjs";
/// The watch tells of each change of these.
const TOLD: &[&str] = &["edit", "build", "new-source", "new-file", "deleted-file"];
/// News wait for 500 ms at most, and a look follows.
const DUE: Duration = Duration::from_millis(900);

pub fn asked() -> bool {
    std::env::var("HUNT_BUSY").is_ok_and(|v| v == "1")
}

pub fn create(root: &Path) {
    let asks = format!("test('t',()=>{{fs.existsSync('{NAME}');even(2)}});\n");
    put(root, READER, &test(&asks));
}

pub struct Busy {
    stop: Arc<AtomicBool>,
    /// Held while the folder is there, and by who copies the disk.
    there: Arc<Mutex<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Busy {
    pub fn start(roots: Vec<PathBuf>) -> Self {
        let (stop, there) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(())));
        let (ends, held) = (stop.clone(), there.clone());
        let thread = thread::spawn(move || {
            let mut pauses = Random::seeded(1401);
            while !ends.load(Relaxed) {
                for root in &roots {
                    let name = root.join(NAME);
                    let _one = held.lock().unwrap();
                    fs::create_dir_all(name.parent().unwrap()).unwrap();
                    fs::create_dir(&name).unwrap();
                    fs::remove_dir(&name).unwrap();
                }
                thread::sleep(Duration::from_millis(60 + pauses.below(160) as u64));
            }
        });
        let thread = Some(thread);
        Self {
            stop,
            there,
            thread,
        }
    }

    /// While `f` works the folder is not there.
    pub fn without<T>(&self, f: impl FnOnce() -> T) -> T {
        let _held = self.there.lock().unwrap();
        f()
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        let ended = self.thread.take().unwrap().join();
        if !thread::panicking() {
            ended.unwrap();
        }
    }
}

impl Hunt {
    /// A run that can end while the step is told of.
    pub fn run_something(&mut self, at: usize, r: &mut Random) {
        let module = r.below(world::MODULES);
        let text = format!("export default 2; // busy {}\n", self.fresh());
        put(&self.root(at), &format!("src/m{module}.mjs"), &text);
        let begun = Instant::now();
        while !self.trees[at].engine().control().executing && begun.elapsed() < 3 * DUE {
            self.trees[at].turn();
        }
        if r.below(2) == 0 {
            // It ends beside news of the folder, which say nothing about it.
            while self.trees[at].engine().control().executing && begun.elapsed() < 5 * DUE {
                self.slow_turn(at, r);
            }
        } else {
            // Most often it ends in this time, and the engine hears of it only when
            // it also hears of the step.
            thread::sleep(Duration::from_millis(r.below(1_200) as u64));
        }
    }

    /// As long as news wait at least, so what one turn read the next one looks at.
    fn slow_turn(&mut self, at: usize, r: &mut Random) {
        self.trees[at].turn();
        thread::sleep(Duration::from_millis(110 + r.below(90) as u64));
    }

    /// Nobody asks for a look at everything.
    pub fn compare_told(&mut self, at: usize, step: &str, r: &mut Random) {
        let begun = Instant::now();
        let runs = |h: &Self| h.trees[at].engine().control().running;
        while begun.elapsed() < DUE || runs(self) && begun.elapsed() < 5 * DUE {
            self.slow_turn(at, r);
        }
        if !TOLD.contains(&step) {
            return;
        }
        let files = world::truth(&self.root(at)).len();
        let whole = self.trees[at].settle(files);
        self.count("compared after the news alone");
        self.check(at, "after the news alone", whole);
    }
}
