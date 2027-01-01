use super::*;
use std::fs;

impl Listing {
    /// As one that never stands still.
    pub(in crate::listing) fn hide(&mut self, dir: Directory) {
        let mut folder = Folder::new(u64::MAX);
        folder.hidden = true;
        self.restless.0.insert(dir, folder);
    }
}

const QUICK: u64 = PATIENCE_MS;

fn hidden_after(moves: &[u64]) -> bool {
    let mut folder = Folder::new(moves[0]);
    for &at in moves {
        folder.moved(at, QUICK);
        folder.last = at;
    }
    folder.hidden
}

#[test]
fn only_moves_in_a_row_hide_a_folder() {
    assert!(!hidden_after(&[5]));
    assert!(!hidden_after(&[5, 105]));
    assert!(hidden_after(&[5, 105, 205]));
    assert!(hidden_after(&[5, 2_005, 4_005]));
    // One move every three seconds ends no listing that takes less.
    assert!(!hidden_after(&[5, 3_005, 6_005, 9_005, 12_005]));
    assert!(hidden_after(&[5, 3_005, 3_105, 3_205]));
    let mut folder = Folder::new(5);
    for at in [5, 3_005, 6_005] {
        folder.moved(at, 3_000);
        folder.last = at;
    }
    assert!(folder.hidden && folder.pause == 6_000);
}

#[test]
fn a_folder_that_moves_again_soon_is_hidden_for_longer() {
    let mut folder = Folder::new(0);
    let mut now = 0;
    let mut pauses = vec![];
    for _ in 0..7 {
        for _ in 0..3 {
            now += 100;
            folder.moved(now, QUICK);
            folder.last = now;
        }
        assert!(folder.hidden);
        pauses.push(folder.pause);
        now = folder.due();
        folder.free(now);
    }
    assert_eq!(pauses, [1_000, 2_000, 4_000, 8_000, 16_000, 30_000, 30_000]);
    now += LONGEST_MS;
    for _ in 0..3 {
        now += 100;
        folder.moved(now, QUICK);
        folder.last = now;
    }
    assert_eq!(folder.pause, STILL_MS);
}

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().canonicalize().unwrap();
        let dir = dir.join(format!("squeal-restless-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("data")).unwrap();
        Self(dir)
    }
    fn write(&self, name: &str) {
        std::thread::sleep(std::time::Duration::from_millis(12));
        fs::write(self.0.join(name), "").unwrap();
    }
    fn read(&self) -> Option<Read> {
        now_read(&Root::open(&self.0).unwrap(), "data").unwrap()
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

/// It is not enough that it looks as before: it had to be so since the last move.
#[test]
fn a_folder_is_still_only_after_its_pause() {
    let dir = Dir::new("still");
    let mut folder = Folder::new(100);
    (folder.hidden, folder.pause, folder.seen) = (true, 1_000, dir.read());
    let still = |folder: &Folder, now| folder.still(dir.read().as_ref(), now);
    assert!(!still(&folder, 1_099));
    assert!(still(&folder, 1_100));
    dir.write("data/new");
    assert!(!still(&folder, 1_100));
    folder.seen = dir.read();
    folder.last = 1_100;
    assert!(!still(&folder, 2_099) && still(&folder, 2_100));
    // It moved while it was read.
    assert!(!folder.still(None, 9_000));
    folder.seen = None;
    assert!(!still(&folder, 9_000) && !folder.still(None, 9_000));
}

/// A look compares the folders that it came through with what they were.
#[test]
fn a_hidden_folder_may_move_during_a_look_but_not_be_another_one() {
    for (hidden, change, stands) in [
        (false, "", true),
        (false, "data/new", false),
        (true, "data/new", true),
        (true, "another", false),
    ] {
        let dir = Dir::new(&format!("same-{hidden}-{}", change.len()));
        dir.write("data/file");
        std::thread::sleep(std::time::Duration::from_millis(12));
        let mut root = Root::open(&dir.0).unwrap();
        if hidden {
            let stat = statat(&root.fd, "data", NOFOLLOW).unwrap();
            root.restless = vec![("data".into(), stat)];
        }
        let mut walk = crate::listing::inspect::Walk::default();
        walk.inspect(&root, Path::new("data/file")).unwrap();
        walk.spill();
        if change == "another" {
            fs::rename(dir.0.join("data"), dir.0.join("away")).unwrap();
            fs::create_dir(dir.0.join("data")).unwrap();
            dir.write("data/file");
        } else if !change.is_empty() {
            dir.write(change);
        }
        let threads = crate::listing::split::Threads::new(1);
        let same = walk.verify(threads, &root).is_ok();
        assert_eq!(same, stands, "{hidden} {change}");
    }
}
