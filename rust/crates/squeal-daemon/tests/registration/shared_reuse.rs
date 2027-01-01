//! 032-1331. When an export is unpacked again, without a clock.
use super::*;

/// When takes of `cost` seconds begin, if a file wants one at each second.
fn takes(cost: u64, during: u64, soon: bool, worktrees: u32) -> Vec<u64> {
    let zero = Instant::now();
    let at = |s: u64| zero + Duration::from_secs(s);
    let after = |ended: u64| Pace {
        hash: String::new(),
        ended: at(ended),
        cost: Duration::from_secs(cost),
    };
    let mut pace = after(0);
    let mut began = vec![];
    for now in 0..during {
        if at(now) >= pace.due(soon, worktrees) {
            began.push(now);
            pace = after(now + cost);
        }
    }
    began
}

#[test]
fn a_take_rests_in_proportion_to_its_cost() {
    // Twelve minutes of results, one each second.
    assert_eq!(takes(1, 720, true, 5).len(), 34);
    assert_eq!(takes(5, 720, true, 5).len(), 11);
    assert_eq!(takes(1, 100, true, 5), [20, 41, 62, 83]);
    // What cannot win: five worktrees of one reader share its part.
    assert_eq!(takes(5, 720, false, 1).len(), 6);
    assert_eq!(takes(5, 720, false, 5), [500]);
    assert_eq!(takes(60, 720, false, 9), [600]);
    // A small export does not keep the thread busy either.
    assert_eq!(takes(0, 100, false, 1), [30, 60, 90]);
}

#[test]
fn an_edit_is_its_file_and_new_names_are_their_folder() {
    let mut edits = Edits(HashSet::new());
    edits.add("a/b.mjs", false);
    edits.add("top.mjs", true);
    edits.add("c/new.mjs", true);
    let mut all: Vec<_> = edits.0.iter().map(String::as_str).collect();
    all.sort_unstable();
    assert_eq!(all, ["./", "a/b.mjs", "c/", "c/new.mjs", "top.mjs"]);
}

#[test]
fn what_is_due_always_has_a_time_to_look_again() {
    let zero = Instant::now();
    let at = |s: u64| zero + Duration::from_secs(s);
    let every = Duration::from_secs(30);
    // It rests: at its time, and no sooner.
    assert_eq!(again(at(50), at(10), at(11), every), at(50));
    // It was due, and the look failed: as CI is asked, or by its cost.
    assert_eq!(again(at(10), at(10), at(11), every), at(41));
    assert_eq!(again(at(5), at(10), at(15), every), at(115));
    assert_eq!(again(at(5), at(10), at(99), every), at(699));
    let hour = Duration::from_secs(3600);
    assert_eq!(again(at(5), at(10), at(99), hour), at(699));
}

#[test]
fn git_is_asked_less_and_less_often_while_it_fails() {
    let pauses = |every| {
        let mut last = None;
        let mut all = vec![];
        for _ in 0..7 {
            let pause = Pause::after(last.take(), "a", Duration::from_secs(every));
            assert!(!pause.over(Instant::now()) && pause.over(pause.until));
            all.push(pause.length.as_secs());
            last = Some(pause);
        }
        all
    };
    assert_eq!(pauses(30), [30, 60, 120, 240, 480, 600, 600]);
    assert_eq!(pauses(1), [1, 2, 4, 8, 16, 32, 64]);
    assert_eq!(pauses(3600)[0], 600);
}

#[test]
fn the_pause_of_something_else_is_the_first_again() {
    let every = Duration::from_secs(30);
    let mut last = None;
    let of = ["a", "a", "a", "b", "b", "a"];
    let lengths = of.map(|of| {
        let pause = Pause::after(last.take(), of, every);
        last.insert(pause).length.as_secs()
    });
    assert_eq!(lengths, [30, 60, 120, 30, 60, 30]);
}
