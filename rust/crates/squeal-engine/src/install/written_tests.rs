//! The rule for one file, by what one run after the other does.
use super::*;

/// (quiet before it, how long it takes, who writes: in the run, before it)
fn play(runs: &[(u64, u64, bool, bool)]) -> bool {
    let (mut w, mut now, mut n) = (Watched::default(), 0, 0);
    let look = |n: u64| Look {
        digest: String::new(),
        last: String::new(),
        files: format!("other\0same\nfile\0{n}\n"),
    };
    w.files = look(0).files;
    for &(quiet, ran, during, before) in runs {
        now += quiet * 1000;
        n += u64::from(before);
        w.between(&look(n));
        w.began = now;
        now += ran * 1000;
        n += u64::from(during);
        w.end(&look(n), now);
        assert!(!w.own.contains("other"));
    }
    w.own.contains("file")
}
const AT_ONCE: (u64, u64, bool, bool) = (0, 5, true, false);

#[test]
fn a_file_is_the_runs_own_after_two_that_followed_enough_quiet() {
    let (a, b) = ((30, 5, true, false), (60, 5, true, false));
    assert!(play(&[AT_ONCE, AT_ONCE, a, b]));
    assert!(!play(&[AT_ONCE, AT_ONCE, a]));
    // The first change can be an edit made during a run, long after the last.
    assert!(!play(&[(3_600, 5, true, false), a]));
    // Runs at once count for nothing.
    assert!(!play(&[AT_ONCE; 9]));
    assert!(!play(&[
        AT_ONCE,
        (29, 1, true, false),
        (29, 1, true, false)
    ]));
}

#[test]
fn a_run_that_leaves_the_file_starts_the_row_again() {
    let (a, b) = ((30, 5, true, false), (60, 5, true, false));
    let still = (60, 5, false, false);
    assert!(!play(&[AT_ONCE, a, still, b]));
    assert!(!play(&[AT_ONCE, a, still, b, a]));
    assert!(play(&[AT_ONCE, a, still, AT_ONCE, a, b]));
}

#[test]
fn a_change_between_two_runs_is_somebody_elses() {
    let (a, b) = ((30, 5, true, false), (60, 5, true, false));
    assert!(!play(&[AT_ONCE, a, (60, 5, true, true)]));
    assert!(!play(&[AT_ONCE, a, (60, 5, true, true), a]));
    assert!(!play(&[AT_ONCE, a, b, (60, 5, true, true)]));
    assert!(!play(&[AT_ONCE, a, b, (60, 5, false, true)]));
    assert!(play(&[AT_ONCE, a, b, (60, 5, false, false)]));
}

#[test]
fn a_slow_test_needs_more_quiet() {
    let run = |quiet| (quiet, 90, true, false);
    assert!(!play(&[AT_ONCE, run(30), run(60), run(120)]));
    assert!(play(&[
        AT_ONCE,
        run(30),
        run(60),
        run(120),
        run(240),
        run(480)
    ]));
}
