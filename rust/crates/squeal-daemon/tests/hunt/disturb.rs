//! Somebody writes all the time where a test lists, as the engine takes its
//! turns (`HUNT_DISTURB=1`, 032-1385, 032-1394). The names and what they say
//! stay as they are, so no verdict depends on who was first.
use super::{
    Hunt,
    world::{LISTED, put},
};
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

/// After these it writes.
pub const STEPS: &[&str] = &[
    "edit",
    "build",
    "folder",
    "checkout",
    "new-source",
    "walk-tree",
    "new-file",
    "deleted-file",
];
const WRITES: Duration = Duration::from_millis(570);

pub fn asked() -> bool {
    std::env::var("HUNT_DISTURB").is_ok_and(|v| v == "1")
}

/// Two, so that the count of the names stays even.
pub fn files(root: &Path) {
    put(root, &format!("{LISTED}/busy-a"), "2");
    put(root, &format!("{LISTED}/busy-b"), "2");
}

impl Hunt {
    /// It ends before anybody copies the disk.
    pub fn disturb(&mut self, at: usize) {
        let root = self.root(at);
        // A source file with the same bytes again, so that there is a look.
        let source = root.join("src/m0.mjs");
        fs::write(&source, fs::read(&source).unwrap()).unwrap();
        let begun = Instant::now();
        let writer = thread::spawn(move || {
            let new = root.join(".hunt-busy");
            let mut count = 0;
            while begun.elapsed() < WRITES || count < 12 {
                fs::write(&new, "2").unwrap();
                fs::rename(&new, root.join(LISTED).join("busy-a")).unwrap();
                count += 1;
                thread::sleep(Duration::from_micros(1_100));
            }
            count
        });
        while begun.elapsed() < WRITES + Duration::from_millis(250) {
            self.trees[at].turn();
        }
        assert!(writer.join().unwrap() > 10, "nobody disturbed");
        self.count("disturbed");
    }
}
