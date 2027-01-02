use super::{rests::ROUND_MS, *};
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
    /// One that was last found as it is now.
    pub(in crate::listing) fn hide_still(&mut self, name: &str, dir: Directory, now: u64) {
        let mut folder = Folder::new(now);
        folder.hidden = true;
        folder.seen = now_read(&Root::open(&self.repo.root).unwrap(), name).unwrap();
        self.restless.0.insert(dir, folder);
    }
}

const QUICK: u64 = PATIENCE_MS;

/// When these moves hide a folder.
fn hides(mut folder: Folder, moves: impl Iterator<Item = (u64, bool)>) -> Option<u64> {
    for (at, cut) in moves {
        folder.moved(at, QUICK, cut);
        folder.last = at;
        if folder.hidden {
            return Some(at);
        }
    }
    None
}
/// So nobody is held up without end, and the time begins anew.
#[test]
fn a_result_meanwhile_keeps_a_folder_listed() {
    let mut folder = Folder::new(0);
    for (at, cut) in each(100, 60_000) {
        folder.moved(at, QUICK, cut);
        folder.last = at;
        if at % 9_000 == 5 {
            folder.from = None;
        }
    }
    assert!(!folder.hidden);
}
fn each(ms: u64, to: u64) -> impl Iterator<Item = (u64, bool)> {
    (5..=to).step_by(ms as usize).map(|at| (at, true))
}

/// A build that ends sooner hides nothing, however many looks it ends.
#[test]
fn a_folder_is_hidden_once_it_has_held_somebody_up_for_long() {
    assert_eq!(hides(Folder::new(0), each(100, 9_905)), None);
    assert_eq!(hides(Folder::new(0), each(100, 60_000)), Some(10_005));
    assert_eq!(hides(Folder::new(0), each(1_900, 60_000)), Some(11_405));
    // One move every three seconds ends no listing that takes less.
    assert_eq!(hides(Folder::new(0), each(3_000, 600_000)), None);
    // Nobody waits.
    let idle = each(100, 60_000).map(|(at, _)| (at, false));
    assert_eq!(hides(Folder::new(0), idle), None);
    // Two builds, with a pause between.
    let builds = each(100, 8_000).chain(each(100, 8_000).map(|(at, cut)| (at + 11_000, cut)));
    assert_eq!(hides(Folder::new(0), builds), None);
}

fn hidden(now: u64) -> Folder {
    let mut folder = Folder::new(0);
    (folder.hidden, folder.last) = (true, now);
    folder.watch(now, 0);
    folder
}

/// Else each pause of the same writing would hold everybody up once more.
#[test]
fn what_goes_on_after_a_release_hides_the_folder_at_once() {
    for (after, at_once) in [(300, true), (9_999, true), (10_000, false)] {
        let mut folder = hidden(0);
        folder.free(50_000);
        let first = std::iter::once((50_000 + after, true));
        assert_eq!(hides(folder, first).is_some(), at_once, "{after}");
    }
}

/// It stands still for a moment, or for longer than it did between two moves.
#[test]
fn the_pause_of_a_hidden_folder_is_short_whoever_wrote_there() {
    let mut folder = Folder::new(0);
    for _ in 0..40 {
        folder.watch(1_000, 0);
        folder.last = 1_000;
        assert_eq!(folder.due(), 1_200);
        folder.free(1_200);
    }
    for (gap, pause) in [
        (90, 200),
        (100, 200),
        (300, 600),
        (700, 1_000),
        (5_000, 1_000),
    ] {
        folder.gap = gap;
        assert_eq!(folder.due(), 1_000 + pause, "{gap}");
    }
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
    (folder.hidden, folder.least, folder.seen) = (true, 1_000, dir.read());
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
fn a_test_that_rests_waits_for_a_folder_that_moves_then() {
    let dir = Dir::new("rest");
    let mut folder = Folder::new(0);
    let mut looks = vec![];
    folder.suspect(1_000);
    while let Some(at) = folder.probe.as_ref().map(|p| p.at()) {
        looks.push(at);
        folder.probed(dir.read(), at);
    }
    assert!(!folder.awaited);
    assert_eq!(looks[..4], [1_250, 1_500, 2_000, 3_000]);
    assert!(looks.len() == 8 && looks[7] < 40_000);
    // A move, and one during the first look.
    for first in [true, false] {
        let mut folder = Folder::new(0);
        folder.suspect(1_000);
        if first {
            folder.probed(dir.read(), 1_250);
            assert!(!folder.awaited);
            dir.write("data/new");
            folder.probed(dir.read(), 1_500);
        } else {
            folder.probed(None, 1_250);
        }
        // It is listed as before, so who asks has the runs that it had before.
        assert!(folder.awaited && !folder.hidden && folder.probe.is_none());
        assert_eq!(folder.due(), folder.last + STILL_MS);
    }
}

/// Who rests waits for it in a round, and for no longer than its pause.
fn round(folder: &mut Folder, tests: u32, now: &mut u64) -> Option<u64> {
    folder.last = *now; // the move that refused the last run
    (0..tests).for_each(|_| folder.suspect(*now));
    folder.probe.as_ref()?;
    folder.probed(None, *now + 250);
    assert!(folder.awaited);
    let pause = folder.due() - folder.last;
    *now = folder.due();
    folder.free(*now);
    Some(pause)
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
            assert!(folder.matters(now + 560_000));
        }
        let first = [STILL_MS, 1_000, 2_000, 4_000, 8_000, 16_000];
        assert_eq!(pauses[..6], first, "{tests}");
        assert_eq!(pauses[6..], [LONGEST_MS; 4], "{tests}");
        assert!(!folder.matters(now + 610_000));
        // Who asks has one more.
        folder.asked(now);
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
    assert_eq!(round(&mut folder, 4, &mut now), Some(2 * ROUND_MS));
}

/// Its pause can be long, but the quiet counts from the last move.
#[test]
fn a_hidden_folder_is_looked_at_more_often_than_it_can_be_listed() {
    let mut folder = hidden(100);
    folder.watch(100, LONGEST_MS);
    assert_eq!(folder.look_at(), 100 + LOOK_MS);
    // The last look before its end is at its end.
    folder.checked = 30_050;
    assert_eq!(folder.look_at(), 100 + LONGEST_MS);
    folder.asked(30_060);
    assert_eq!(folder.due(), 100 + STILL_MS);
    // After a minute in which nobody asked there are fewer.
    folder.checked = 91_000;
    assert_eq!(folder.look_at(), 91_000 + LATER_MS);
    folder.asked(91_100);
    assert_eq!(folder.look_at(), 91_000 + LOOK_MS);
    // One that takes long has fewer too.
    folder.took = Duration::from_millis(8);
    assert_eq!(folder.look_at(), 91_000 + 400);
}
