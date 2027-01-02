use super::*;
use std::fs;

/// For `rounds.rs`.
#[cfg(target_os = "linux")]
impl Listing {
    /// As one that never stands still.
    pub(in crate::listing) fn hide(&mut self, dir: Directory) {
        let mut folder = Folder::new(u64::MAX);
        (folder.hidden, folder.checked) = (true, u64::MAX);
        self.restless.0.insert(dir, folder);
    }
}

const QUICK: u64 = PATIENCE_MS;

fn hidden_after(moves: &[u64]) -> bool {
    hides(moves, true)
}
fn hides(moves: &[u64], cut: bool) -> bool {
    let mut folder = Folder::new(moves[0]);
    for &at in moves {
        folder.moved(at, QUICK, cut);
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
        folder.moved(at, 3_000, true);
        folder.last = at;
    }
    assert!(folder.hidden && folder.pause == 6_000);
}

/// A few names one after another, each listed before the next one comes, are what
/// edits bring. A second later than they would be listed is too late.
#[test]
fn moves_that_end_no_listing_hide_a_folder_only_if_they_go_on() {
    let moves: Vec<_> = (1..=12).map(|n| n * 500).collect();
    assert!(!hides(&moves[..11], false));
    assert!(hides(&moves, false));
    let seldom: Vec<_> = (1..=40).map(|n| n * 3_000).collect();
    assert!(!hides(&seldom, false));
    let mut folder = Folder::new(0);
    for (n, cut) in [true, false, true, false, true].into_iter().enumerate() {
        assert!(!folder.hidden);
        folder.moved(n as u64 * 100, QUICK, cut);
        folder.last = n as u64 * 100;
    }
    assert!(folder.hidden);
}

#[test]
fn a_folder_that_moves_again_soon_is_hidden_for_longer() {
    let mut folder = Folder::new(0);
    let mut now = 0;
    let mut pauses = vec![];
    for _ in 0..7 {
        for _ in 0..3 {
            now += 100;
            folder.moved(now, QUICK, true);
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
        folder.moved(now, QUICK, true);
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

/// What moves while no run is open, somebody else moves.
#[test]
fn a_move_during_a_rest_hides_a_folder() {
    let dir = Dir::new("rest");
    let mut folder = Folder::new(0);
    let mut looks = vec![];
    folder.suspect(1_000);
    while let Some(at) = folder.probe.as_ref().map(|p| p.at()) {
        looks.push(at);
        folder.probed(dir.read(), at);
    }
    assert!(!folder.hidden);
    assert_eq!(looks[..4], [1_250, 1_500, 2_000, 3_000]);
    assert!(looks.len() == 8 && looks[7] < 40_000);
    // A move, and one during the first look.
    for first in [true, false] {
        let mut folder = Folder::new(0);
        folder.suspect(1_000);
        if first {
            folder.probed(dir.read(), 1_250);
            assert!(!folder.hidden);
            dir.write("data/new");
            folder.probed(dir.read(), 1_500);
        } else {
            folder.probed(None, 1_250);
        }
        assert!(folder.hidden && folder.probe.is_none());
        assert!(folder.pause >= STILL_MS && folder.pause <= 2_500);
    }
}

/// It is hidden in a round, whoever rests, and is listed again after its pause.
fn round(folder: &mut Folder, tests: u32, now: &mut u64) -> Option<u64> {
    folder.last = *now; // the move that refused the last run
    (0..tests).for_each(|_| folder.suspect(*now));
    folder.probe.as_ref()?;
    folder.probed(None, *now + 250);
    assert!(folder.hidden);
    *now = folder.due();
    folder.free(*now);
    Some(folder.pause)
}

/// Else what a run leaves behind, which writes after each run, would end each
/// rest, and the test would run for ever.
#[test]
fn a_test_that_rests_again_and_again_only_rests_in_the_end() {
    for tests in [1, 12] {
        let (mut folder, mut now) = (Folder::new(0), 0);
        let mut pauses = vec![];
        while let Some(pause) = round(&mut folder, tests, &mut now) {
            pauses.push(pause);
            folder.touched(true);
            assert!(folder.matters(now + 590_000));
        }
        let long = [LONGEST_MS; 5];
        assert_eq!(pauses[..5], [1_000, 2_000, 4_000, 8_000, 16_000], "{tests}");
        assert_eq!(pauses[5..], long, "{tests}");
        assert!(!folder.matters(now + 610_000));
        // Who asks has one more.
        folder.asked();
        assert!(round(&mut folder, tests, &mut now).is_some());
        assert!(round(&mut folder, tests, &mut now).is_none());
    }
}

/// Somebody else writes at other times than the runs too.
#[test]
fn a_move_before_the_next_run_begins_the_rounds_anew() {
    let (mut folder, mut now) = (Folder::new(0), 0);
    for _ in 0..40 {
        folder.touched(false);
        now += 60_000;
        assert_eq!(round(&mut folder, 4, &mut now), Some(STILL_MS));
    }
    // Later ones can come from what the first run left behind.
    folder.touched(true);
    folder.touched(false);
    assert_eq!(round(&mut folder, 4, &mut now), Some(2 * STILL_MS));
}

/// Its pause can be long, but the quiet counts from the last move.
#[test]
fn a_hidden_folder_is_looked_at_more_often_than_it_can_be_listed() {
    let mut folder = Folder::new(0);
    (folder.hidden, folder.pause, folder.last, folder.checked) = (true, LONGEST_MS, 100, 100);
    assert_eq!(folder.look_at(), 100 + LOOK_MS);
    folder.checked = 28_000;
    assert_eq!(folder.look_at(), 100 + LONGEST_MS);
    folder.asked();
    assert_eq!((folder.due(), folder.pause), (100 + STILL_MS, STILL_MS));
    assert!(folder.look_at() <= 100 + STILL_MS);
}
