//! Somebody writes all the time where a test lists, as the engine takes its
//! turns (`HUNT_DISTURB=1`, 032-1385, 032-1394). The names and what they say
//! stay as they are, so no verdict depends on who was first.
use super::{
    Hunt,
    world::{LISTED, put, test},
};
use crate::random::Random;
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
    if hard() {
        hard_files(root);
    }
}

/// A reviewer's own addition: names and bytes really change while somebody writes,
/// and as the folder is listed again.
pub fn hard() -> bool {
    asked() && std::env::var("HUNT_HARD").is_ok_and(|v| v == "1")
}
pub fn hard_tests(root: &Path) {
    let say = |body: &str| test(&format!("test('t',()=>{{{body}}});\n"));
    put(root, "deep.test.mjs", &say(&format!("even(fs.readdirSync('{LISTED}/deep').length)")));
    put(root, "rec.test.mjs", &say(&format!("even(fs.readdirSync('{LISTED}',{{recursive:true}}).length)")));
    put(root, "val.test.mjs", &say(&format!("even(fs.readFileSync('{LISTED}/val','utf8'))")));
}
pub fn hard_files(root: &Path) {
    put(root, &format!("{LISTED}/deep/x0"), "2");
    put(root, &format!("{LISTED}/deep/x1"), "2");
    put(root, &format!("{LISTED}/val"), "2");
}
fn change(root: &Path, r: &mut Random) -> String {
    let flip = |name: &str| {
        let to = root.join(LISTED).join(name);
        if to.exists() { fs::remove_file(&to).unwrap() } else { fs::write(&to, "2").unwrap() }
        format!("flips {name}")
    };
    match r.below(6) {
        0 | 1 => flip("deep/x2"),
        2 => flip("hard-f"),
        3 => flip("deep/x3"),
        4 => {
            // The folder below goes, and another one comes in its place.
            let deep = root.join(LISTED).join("deep");
            let away = root.join(".build/away");
            fs::rename(&deep, &away).unwrap();
            fs::create_dir(&deep).unwrap();
            let odd = r.below(2);
            for n in 0..2 + odd { fs::write(deep.join(format!("x{n}")), "2").unwrap(); }
            fs::remove_dir_all(&away).unwrap();
            format!("another deep with {}", 2 + odd)
        }
        _ => {
            let v = r.of(&["2", "3", "4", "5"]);
            fs::write(root.join(LISTED).join("val"), v).unwrap();
            format!("val={v}")
        }
    }
}

impl Hunt {
    fn turns_until(&mut self, at: usize, end: Instant) {
        while Instant::now() < end {
            self.trees[at].turn();
        }
    }
    pub fn disturb_hard(&mut self, at: usize, r: &mut Random) {
        let root = self.root(at);
        let source = root.join("src/m0.mjs");
        fs::write(&source, fs::read(&source).unwrap()).unwrap();
        let writes = Duration::from_millis(r.of(&[600, 1_500, 3_000]));
        let pause = r.of(&[1_100, 20_000, 120_000]);
        let (begun, to) = (Instant::now(), root.clone());
        let writer = thread::spawn(move || {
            let new = to.join(".hunt-busy");
            while begun.elapsed() < writes {
                fs::write(&new, "2").unwrap();
                fs::rename(&new, to.join(LISTED).join("busy-a")).unwrap();
                thread::sleep(Duration::from_micros(pause));
            }
        });
        let mut did = vec![];
        for _ in 0..1 + r.below(3) {
            let part = writes.as_millis() as usize / 3;
            self.turns_until(at, Instant::now() + Duration::from_millis(r.below(part) as u64));
            did.push(change(&root, r));
        }
        self.turns_until(at, begun + writes);
        writer.join().unwrap();
        // Before, as, or after it is listed again.
        let late = r.of(&[0, 300, 900, 980, 1_000, 1_020, 1_100, 1_500, 2_100]);
        self.turns_until(at, Instant::now() + Duration::from_millis(late));
        if r.below(4) > 0 {
            did.push(format!("{late} ms after it {}", change(&root, r)));
        }
        let told = r.of(&[1_500, 2_600]);
        self.turns_until(at, Instant::now() + Duration::from_millis(told));
        self.log.push(format!("hard {writes:?} each {pause} us in {at}: {did:?}"));
        eprintln!("{}", self.log.last().unwrap());
        self.count("hard disturbed");
        // A name that git ignores is no news in the base either, so somebody asks.
        self.trees[at].look();
        let since = self.listed_now(at);
        self.count(format!("hard: {since}"));
        self.check(at, "after the hard writer and a look", false);
    }
    /// For the counts: has the lister a current result?
    fn listed_now(&self, at: usize) -> &'static str {
        let e = self.trees[at].engine();
        let files = e.status().files;
        match files.iter().find(|f| f.file.path == "deep.test.mjs") {
            Some(f) if f.current => "deep is current at the check",
            _ => "deep is not current at the check",
        }
    }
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
            while begun.elapsed() < WRITES {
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
        let much = writer.join().unwrap() > 10;
        self.count(if much { "disturbed" } else { "disturbed a little" });
    }
}
