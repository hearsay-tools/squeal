//! 032-1356. Edits that keep coming, each before the tests of the one before
//! it have ended. Every test that they reach still gets its turn, and the
//! first answer of each edit does not wait for the rest.
use super::*;

#[path = "steady/day.rs"]
mod day;
#[path = "steady/runners.rs"]
mod runners;
use day::{Day, held};

/// What the rest waits for the tests of first parts.
const WAIT: u64 = 5_000;

/// One edit of a source that 13 tests load, then one of another test every two
/// seconds. That one and the source's own test take three. Before, nothing but
/// these first parts was listed until the edits ended.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn every_importer_has_its_turn_while_edits_go_on() {
    let takes = |n| if n == 13 || n == 5 { 3_000 } else { 300 };
    let mut day = Day::begin("turn", takes);
    let start = day.now;
    for (value, wrong) in [(2, Some(12)), (3, None)] {
        day.source(value);
        // So many edits go on, however slow the machine is.
        let (from, mut edits) = (day.told.len(), 0);
        let told = |day: &Day| day.told[from..].iter().filter(|t| t.1 != test(13)).count();
        while told(&day) < 13 {
            edits += 1;
            assert!(edits < 40, "{value}: {:?} {:?}", day.lists, day.told);
            day.until(day.now + 2_000);
            day.edit("t13.test.mjs");
        }
        for n in 0..13 {
            let of = day.of(n);
            assert_eq!(of.len(), value - 1, "{n}: {:?}", day.told);
            // The failure and the recovery, each once.
            assert_eq!(of[value - 2].1, wrong != Some(n), "{n}");
        }
    }
    let whole = day.whole();
    assert!(whole[0] < start + WAIT + 3_000, "{start} {:?}", day.lists);
    day.end();
}

/// An edit during that listing has its own test listed and begun before it, and
/// the listing goes on.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_while_the_rest_is_listed_goes_first() {
    let mut day = Day::begin("first", |_| 60_000);
    day.edit("t05.test.mjs");
    while day.e.closes_listing() || day.e.control().ready || day.lists.is_empty() {
        day.step();
    }
    let start = day.now;
    while day.e.partial_inventory() && day.e.discovered_closures() < 2 {
        day.step();
    }
    assert!(day.now >= start + WAIT - 1_000 && day.whole().is_empty());
    let lists = day.lists.len();
    day.edit("t05.test.mjs");
    while day.whole().is_empty() {
        day.step();
    }
    let next = &day.lists[lists];
    assert!(next.1 && next.2 == [test(5)], "{:?}", &day.lists[lists..]);
    let files = day.e.status().files;
    let own = files.iter().find(|f| f.file.path == test(5)).unwrap();
    assert!(matches!(own.phase, Some(Phase::Running(_))), "{own:?}");
    day.open_all();
    day.end();
}

/// The run of a first part goes on beside the whole listing and is told once.
/// One whose key has moved is cut, and what it ran for is not told.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_rest_is_listed_beside_the_run_of_a_first_part() {
    for moved in [false, true] {
        let mut day = Day::begin(&format!("beside-{moved}"), |_| 9_000);
        let start = day.now;
        day.edit("t13.test.mjs");
        day.until(start + 8_000);
        let whole = day.whole();
        assert_eq!(whole.len(), 1, "{:?}", day.lists);
        assert!((start + WAIT..start + WAIT + 2_000).contains(&whole[0]));
        assert!(day.told.is_empty() && day.runs(13) == 1);
        if moved {
            day.edit("t13.test.mjs");
        }
        day.until_rest();
        let told = day.of(13);
        assert_eq!((told.len(), day.runs(13)), (1, 1 + usize::from(moved)));
        assert_eq!(told[0].0 > start + 12_000, moved, "{start} {told:?}");
        assert_eq!(day.told.len(), 1, "{:?}", day.told);
        day.end();
    }
}

/// The content that failed is gone before the rest was listed.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_that_is_undone_meanwhile_tells_nothing() {
    for undo in [2_000, 4_900, 5_300] {
        let mut day = Day::begin(&format!("undone-{undo}"), |_| 9_000);
        let start = day.now;
        let keys = |day: &Day| -> Vec<_> {
            let files = day.e.status().files.into_iter();
            files.map(|f| (f.file.path, f.key, f.current)).collect()
        };
        let before = keys(&day);
        let old = fs::read_to_string(day.t.0.join("repo/t05.mjs")).unwrap();
        day.source(2);
        day.until(start + undo);
        day.t.write("t05.mjs", &old);
        day.e.reconcile();
        day.until_rest();
        assert!(day.told.is_empty(), "{undo}: {:?}", day.told);
        assert_eq!(keys(&day), before, "{undo}");
        day.end();
    }
}

/// An edit comes whenever the listing has read another walk, so no listing of
/// the rest ends between two of them. Each goes on where the last one was.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn edits_closer_together_than_a_listing_do_not_begin_it_anew() {
    let mut day = Day::among("chain", 90, |_| 60_000);
    let start = Instant::now();
    day.source(2);
    day.until(day.now + WAIT);
    let (mut edits, mut most) = (0, 0);
    while day.whole().is_empty() {
        day.step();
        let read = day.e.discovered_closures();
        if read > most.max(4) {
            most = read;
            edits += 1;
            day.edit("t13.test.mjs");
        }
        assert!(start.elapsed() < Duration::from_secs(40), "{edits} {most}");
    }
    assert!(edits > 3, "{edits}");
    day.open_all();
    day.end();
}

/// Each worktree lists as often as it would alone.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn worktrees_edited_together_list_as_often_as_one() {
    let counts = |names: &[&str]| -> Vec<_> {
        let begin = |name: &&str| Day::begin(name, |_| 7_000);
        let mut days: Vec<_> = names.iter().map(begin).collect();
        let before: Vec<_> = days.iter().map(|d| (d.now, d.e.git_looks())).collect();
        for n in 0..2 {
            days.iter_mut().for_each(|d| d.edit("t13.test.mjs"));
            for _ in 0..400 * (n + 1) {
                days.iter_mut().for_each(Day::step);
            }
        }
        let after = days.iter().zip(before);
        let counts = after.map(|(d, b)| (d.whole().len(), d.e.git_looks() - b.1));
        let counts = counts.collect();
        days.into_iter().for_each(Day::end);
        counts
    };
    let alone = counts(&["alone"])[0];
    let together = counts(&["a", "b", "c", "d", "e"]);
    println!("{alone:?} {together:?}");
    assert!(
        together
            .iter()
            .all(|d| d.0 == alone.0 && d.1 <= alone.1 + 2)
    );
}
