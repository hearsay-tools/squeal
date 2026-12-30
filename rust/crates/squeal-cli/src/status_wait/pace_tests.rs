//! Pacing plans, simulated (011 C6; beta.5 R5 W1/W2; R6 032-348).
use super::*;
const MS: fn(u64) -> Duration = Duration::from_millis;
const BASE: Duration = Duration::from_millis(60);

/// A plain pass of `work`, its cut not moved.
fn plain(work: Duration) -> Spent {
    Spent {
        pass: work,
        whole: true,
        ..Spent::default()
    }
}

#[test]
fn a_wait_polls_once_a_second_whatever_the_pass_cost() {
    let mut p = Pace::new(true);
    assert_eq!(p.next(MS(60_000), BASE, plain(MS(5))), Next::Pass(PERIOD));
    assert_eq!(p.next(MS(60_000), BASE, plain(MS(900))), Next::Pass(PERIOD));
    // Many phase pages: the page cost sets a longer period.
    assert_eq!(
        p.next(MS(60_000), MS(1_200), plain(MS(5))),
        Next::Pass(MS(1_200))
    );
}

#[test]
fn a_snapshot_keeps_the_base_cadence() {
    let mut p = Pace::new(false);
    assert_eq!(p.next(MS(700), BASE, plain(MS(30))), Next::Pass(BASE));
}

// 900 ms left and a result 100 ms later: a pass close to the deadline,
// not a sleep through it.
#[test]
fn the_tail_gets_a_pass_with_budget_then_ends() {
    let mut p = Pace::new(true);
    assert_eq!(p.next(MS(900), BASE, plain(MS(40))), Next::Pass(MS(830)));
    assert_eq!(p.next(MS(30), BASE, plain(MS(40))), Next::End(MS(30)));
    assert_eq!(p.next(MS(59), BASE, plain(MS(1))), Next::Pass(TAIL));
    assert_eq!(p.next(MS(60), BASE, plain(MS(1))), Next::Pass(MS(30)));
}

// Zero measured work must not end the wait with time left.
#[test]
fn zero_work_still_plans_a_last_read() {
    let mut p = Pace::new(true);
    assert_eq!(p.next(MS(900), BASE, plain(MS(0))), Next::Pass(MS(870)));
    assert_eq!(p.next(MS(30), BASE, plain(MS(0))), Next::End(MS(30)));
}

// Review of c38ea0785e: a cheap pass plans to wake 31 ms before the
// deadline. A wake 1 to 5 ms late still makes the read; a wake past the
// cushion keeps the cut.
#[test]
fn a_slightly_late_wake_still_makes_the_last_read() {
    let mut p = Pace::new(true);
    let Next::Pass(pause) = p.next(MS(900), BASE, plain(MS(1))) else {
        panic!("no last pass");
    };
    assert_eq!(pause, MS(869));
    for late in 0..=20 {
        assert!(may_start(MS(900) - pause - MS(late)), "late by {late} ms");
    }
    assert!(!may_start(MS(900) - pause - MS(22)));
    assert!(!may_start(MS(0)));
}

#[test]
fn many_phase_pages_do_not_lengthen_the_tail() {
    let mut p = Pace::new(true);
    let pages = MS(1_200);
    assert_eq!(
        p.next(MS(1_200), pages, plain(MS(40))),
        Next::Pass(MS(1_130))
    );
    assert_eq!(p.next(MS(70), pages, plain(MS(40))), Next::Pass(MS(30)));
    assert_eq!(p.next(MS(40), pages, plain(MS(40))), Next::End(MS(40)));
}

#[test]
fn a_slow_pass_starts_the_last_pass_earlier_but_within_one_period() {
    let mut p = Pace::new(true);
    assert_eq!(p.next(MS(1_300), BASE, plain(MS(300))), Next::Pass(MS(970)));
    // Never reserve more than one period, and never sleep past the end.
    assert_eq!(
        p.next(MS(1_500), BASE, plain(MS(5_000))),
        Next::Pass(MS(500))
    );
    // Less than the reserve left: the least gap, not an immediate pass.
    assert_eq!(p.next(MS(300), BASE, plain(MS(5_000))), Next::Pass(TAIL));
}

// Review of bb54647c2b: 900 ms left after a 900 ms pass, then a 5 ms
// pass. The overestimate must not end the wait 895 ms early.
#[test]
fn a_slow_pass_then_a_fast_one_looks_again_near_the_deadline() {
    let mut p = Pace::new(true);
    assert_eq!(p.next(MS(900), BASE, plain(MS(900))), Next::Pass(TAIL));
    assert_eq!(p.next(MS(865), BASE, plain(MS(5))), Next::Pass(MS(830)));
    assert_eq!(p.next(MS(30), BASE, plain(MS(5))), Next::End(MS(30)));
}

// Simulated tails with up to 5 ms of scheduler slip on each wake: tail
// passes are at least TAIL apart, every planned pass still starts, and
// the wait ends with less than two TAILs left.
#[test]
fn the_tail_never_spins_and_ends_close_to_the_deadline() {
    let works: [[u64; 4]; 5] = [
        [900, 5, 5, 5],
        [5, 5, 5, 5],
        [300, 1, 300, 1],
        [40, 40, 40, 40],
        [0, 0, 0, 0],
    ];
    for works in works {
        for start in [MS(900), MS(1_100), MS(2_500)] {
            for slip in [0, 1, 5] {
                for base in [BASE, MS(1_200)] {
                    let mut p = Pace::new(true);
                    let mut left = start;
                    let mut passes = 0;
                    let mut i = 0;
                    loop {
                        let work = MS(works[i % works.len()]).min(left);
                        left -= work;
                        i += 1;
                        match p.next(left, base, plain(work)) {
                            Next::Pass(pause) => {
                                assert!(pause >= TAIL, "{works:?} {start:?}: {pause:?}");
                                left = left.saturating_sub(pause + MS(slip));
                                assert!(may_start(left), "{works:?} {start:?} {slip}");
                                passes += 1;
                                assert!(passes <= 60, "{works:?} {start:?} spins");
                            }
                            Next::End(rest) => {
                                assert!(rest < TAIL * 2, "{works:?} {start:?}: {rest:?}");
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn moved(work: Duration) -> Spent {
    Spent {
        moved: true,
        ..plain(work)
    }
}

// R6: a cut that moved under its pass is no proof either way. One fresh
// recheck at the base cadence, never two in a row; an unmoved cut keeps
// the period.
#[test]
fn a_moved_cut_gets_one_recheck_then_the_period() {
    let mut p = Pace::new(true);
    assert_eq!(p.next(MS(10_000), BASE, plain(MS(5))), Next::Pass(PERIOD));
    assert_eq!(p.next(MS(9_000), BASE, moved(MS(5))), Next::Pass(BASE));
    assert_eq!(p.next(MS(8_900), BASE, moved(MS(5))), Next::Pass(PERIOD));
    assert_eq!(p.next(MS(7_900), BASE, moved(MS(5))), Next::Pass(BASE));
    assert_eq!(p.next(MS(7_800), BASE, plain(MS(5))), Next::Pass(PERIOD));
    // Many phase pages: the recheck waits the page cadence.
    assert_eq!(
        p.next(MS(6_800), MS(600), moved(MS(5))),
        Next::Pass(MS(600))
    );
    // A snapshot already polls at the base cadence.
    let mut s = Pace::new(false);
    assert_eq!(s.next(MS(700), BASE, moved(MS(5))), Next::Pass(BASE));
}

/// Passes until the wait ends: `cost(i)` is pass `i`'s spend, which is
/// subtracted from the time left. Returns the time left as each pass
/// started.
fn simulate(left: Duration, base: Duration, mut cost: impl FnMut(usize) -> Spent) -> Vec<Duration> {
    let mut p = Pace::named(left);
    let mut left = left;
    let mut starts = vec![];
    let mut immediate = false;
    let mut least = Duration::MAX;
    loop {
        starts.push(left);
        assert!(starts.len() <= 200, "spins: {starts:?}");
        let spent = cost(starts.len() - 1);
        left = left.saturating_sub(spent.pass);
        if spent.whole && !spent.refresh {
            least = least.min(spent.pass);
        }
        let rechecking = p.rechecking;
        match p.next(left, base, spent) {
            Next::Pass(pause) => {
                if pause.is_zero() {
                    assert!(spent.moved && !rechecking && !immediate, "{starts:?}");
                    assert!(may_start(left) && left <= PERIOD.max(base), "{starts:?}");
                    immediate = true;
                } else {
                    assert!(pause >= TAIL, "{pause:?} {starts:?}");
                }
                left = left.saturating_sub(pause);
                if !p.may_start(left) {
                    return starts;
                }
            }
            Next::End(rest) => {
                // 032-1207: or no whole look fits after the least gap.
                let short = least != Duration::MAX && rest < least + TAIL;
                assert!(rest < TAIL * 2 || short, "{rest:?} {starts:?}");
                return starts;
            }
        }
    }
}

// A cut that keeps moving (results publish all through the wait) costs at
// most two passes a period, plus the deadline's own.
#[test]
fn a_cut_that_keeps_moving_costs_at_most_two_passes_a_period() {
    for work in [1, 5, 40, 300] {
        for base in [BASE, MS(600)] {
            let starts = simulate(MS(20_000), base, |_| moved(MS(work)));
            assert!(
                starts.len() <= 2 * 20 + 4,
                "{work} {base:?}: {}",
                starts.len()
            );
        }
    }
}

// The cut moves twice in the last second: one recheck, then the last pass
// planned on the measured cost. No third look, no pass past the deadline.
#[test]
fn a_cut_moving_twice_in_the_last_interval_stays_bounded() {
    let starts = simulate(MS(1_400), BASE, |i| moved(MS(if i == 0 { 5 } else { 80 })));
    assert!(starts.len() <= 4, "{starts:?}");
    assert!(
        starts[1..].iter().all(|l| *l <= MS(1_400 - 5 - 60)),
        "{starts:?}"
    );
}

/// A refresh first (its call `refresh`, its cut `moved`), then plain passes
/// of `plain` (a `plain - 10` ms Status call and 10 ms of other work).
fn after_refresh(left: u64, refresh: u64, moved: bool, plain: u64) -> Vec<Duration> {
    simulate(MS(left), BASE, |i| {
        if i == 0 {
            Spent {
                pass: MS(refresh + 1),
                call: MS(refresh),
                refresh: true,
                moved,
                whole: true,
            }
        } else {
            Spent {
                pass: MS(plain),
                call: MS(plain - 10),
                whole: true,
                ..Spent::default()
            }
        }
    })
}

// R6 F4: after a refresh pass the next pass makes a plain Status call the
// refresh pass did not. R5 left it out and started its last pass with 31 ms
// for an 80 ms pass. The refresh call is only a fallback estimate, faster
// or slower than the plain call: either way the last pass starts with its
// measured cost plus TAIL, close to the deadline, and the wait spends at
// most one extra pass learning that cost.
#[test]
fn the_last_pass_counts_a_whole_plain_pass_after_a_refresh() {
    for refresh in [1, 5, 70, 330, 900] {
        for plain in [11, 15, 55, 80] {
            for moved in [false, true] {
                for left in [407, 850, 1_500, 2_500] {
                    let starts = after_refresh(left, refresh, moved, plain);
                    let why = format!("{refresh} {plain} {moved} {left}: {starts:?}");
                    let last = *starts.last().unwrap();
                    assert!(starts.len() <= 5, "{why}");
                    if MS(left) >= MS(refresh + 1) + (MS(plain) + TAIL) * 4 {
                        assert!(last >= MS(plain), "last pass lacks budget: {why}");
                        assert!(last <= MS(plain) + TAIL * 2, "last pass too early: {why}");
                    }
                }
            }
        }
    }
}

#[path = "pace_final_tests.rs"]
mod final_read;

#[path = "pace_whole_tests.rs"]
mod whole_look;

#[path = "pace_moving_tests.rs"]
mod moving_tail;
