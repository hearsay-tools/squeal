//! 032-1356. Edits that keep coming, each before the tests that the one before
//! it reached have all run.
use super::*;

#[path = "steady/day.rs"]
mod day;
use day::{Day, held};

/// How long a far test takes: 6 s of the wall, so it is a slow one and shares
/// no run with the near ones.
const FAR: u64 = 60_000;

/// `t05.test.mjs` is the source's own test, three more import the source
/// themselves, and four others through `via.mjs`. A first part has room for four.
fn near_and_far(name: &str, takes: fn(usize) -> u64) -> Day {
    near_ones(name, 3, takes)
}
fn near_ones(name: &str, near: usize, takes: fn(usize) -> u64) -> Day {
    let (t, seed) = stopped(&format!("steady-{name}"), 0);
    let config = t.0.join("repo/squeal.config.json");
    let text = fs::read_to_string(&config).unwrap();
    let four = text.replace(r#""tierSize":2"#, r#""tierSize":4"#);
    assert_ne!(text, four);
    fs::write(&config, four).unwrap();
    t.write("via.mjs", "export {default} from './t05.mjs';");
    for n in (0..near).chain([5]) {
        t.write(&test(n), &held(n, "t05"));
    }
    for n in 6..10 {
        t.write(&test(n), &held(n, "via"));
    }
    Day::begin(t, seed, takes)
}
fn quick_ones(n: usize) -> u64 {
    if n > 5 { FAR } else { 300 }
}

/// The source and its own test by turns, as an agent works, and no list of all
/// between two edits. Before, the near tests ran after the first edit alone:
/// each first part took the next tests, and an edit forgot those of the parts
/// before it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_near_tests_run_again_after_each_edit_of_their_source() {
    let mut day = near_and_far("near", quick_ones);
    for edit in 1..=5 {
        day.source(1 + edit);
        let limit = day.now + FAR / 2;
        day.until_or(limit, |day| (0..3).all(|n| day.of(n).len() == edit));
        day.edit("t05.test.mjs");
        // By then the next part has taken others.
        day.until_or(limit, |day| day.of(5).len() == 2 * edit);
        assert!(!day.lists.last().unwrap().1.contains(&test(0)));
    }
    assert!(day.lists.iter().all(|l| l.0), "{:?}", day.lists);
    day.end();
}

/// The last whole list names both, and a first part ran them.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_near_test_that_is_gone_or_reads_the_source_no_more_does_not_run() {
    let mut day = near_and_far("gone", quick_ones);
    let limit = day.now + FAR / 2;
    day.source(2);
    day.until_or(limit, |day| day.of(2).len() == 1);
    assert_eq!([0, 1, 2].map(|n| day.runs(n)), [1; 3], "{:?}", day.lists);
    remove(&day.t, &test(1));
    day.t.write(&test(2), &held(2, "t13"));
    day.e.reconcile();
    day.until_or(limit, |day| day.of(2).len() == 2);
    assert!(day.e.partial_inventory(), "{:?}", day.lists);
    let lists = day.lists.len();
    for edit in 2..=3 {
        day.source(1 + edit);
        let limit = day.now + FAR / 2;
        day.until_or(limit, |day| day.of(0).len() == edit);
    }
    let after = &day.lists[lists..];
    let part = |l: &(bool, Vec<String>)| l.0 && !l.1.contains(&test(1));
    assert!(after.iter().all(part), "{after:?}");
    assert_eq!([1, 2].map(|n| day.runs(n)), [1, 2]);
    day.end();
}

/// The own test is a slow one and was edited too, so it runs alone and first.
/// Meanwhile something has to be listed again. The next tests were listed then,
/// and those that waited had lost their place.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn near_tests_that_wait_for_the_own_test_keep_their_turn() {
    let mut day = near_and_far("turn", |n| if n > 4 { FAR } else { 300 });
    day.edit("t05.test.mjs");
    day.source(2);
    let limit = day.now + 3 * FAR;
    day.until_or(limit, |day| day.runs(5) == 1);
    assert_eq!([0, 1, 2].map(|n| day.runs(n)), [0; 3], "{:?}", day.lists);
    day.t.write("unread.mjs", "");
    day.e.reconcile();
    day.until_or(limit, |day| (0..3).all(|n| day.of(n).len() == 1));
    assert!(day.lists.iter().all(|l| l.0), "{:?}", day.lists);
    // The own test ended and holds no place, so there is one for a far test.
    let far: usize = (6..10).map(|n| day.runs(n)).sum();
    assert!(far <= 1, "{:?}", day.lists);
    day.end();
}

/// One edit, and more near tests than a first part has room for. Those that ran
/// stay in the next part until they are judged, or their results are lost. But
/// the next ones have the places. Else they wait until the own test, a slow one,
/// has run alone.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn near_tests_that_ran_are_judged_and_give_their_places_to_the_next_ones() {
    let mut day = near_ones("next", 5, |n| if n > 4 { FAR } else { 10_000 });
    day.source(2);
    let limit = day.now + 3 * FAR;
    let began = |day: &Day| (0..5).filter(|&n| day.runs(n) == 1).count();
    day.until_or(limit, |day| began(day) == 3);
    let (first, next): (Vec<_>, Vec<_>) = (0..5).partition(|&n| day.runs(n) == 1);
    day.t.write("unread.mjs", "");
    day.e.reconcile();
    day.until_or(limit, |day| day.runs(5) == 1);
    let (part, files) = day.lists.last().unwrap();
    assert!(*part, "{:?}", day.lists);
    let all = |of: &[usize]| of.iter().all(|&n| files.contains(&test(n)));
    assert!(all(&first) && all(&next), "{:?}", day.lists);
    day.until_or(limit, |day| (0..6).all(|n| day.of(n).len() == 1));
    assert!((0..6).all(|n| day.runs(n) == 1), "{:?}", day.told);
    day.end();
}

/// A near test that takes longer than two edits leave. Twice in a row an edit
/// ended its run, so from then on other tests have the place.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_near_test_whose_runs_the_edits_end_gives_its_place_to_others() {
    let mut day = near_and_far("long", |n| if n > 5 || n == 0 { FAR } else { 300 });
    for edit in 1..=4 {
        day.source(1 + edit);
        let limit = day.now + FAR / 2;
        let begins = edit.min(2);
        day.until_or(limit, |day| {
            day.runs(0) == begins && (1..3).all(|n| day.of(n).len() == edit)
        });
    }
    let named = |l: &&(bool, Vec<String>)| l.1.contains(&test(0));
    assert!(day.lists.iter().all(|l| l.0), "{:?}", day.lists);
    assert!(
        !day.lists.iter().rev().take(2).any(|l| named(&l)),
        "{:?}",
        day.lists
    );
    day.end();
}
