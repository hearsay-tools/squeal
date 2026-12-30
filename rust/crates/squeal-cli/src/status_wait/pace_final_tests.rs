//! 032-489: budget at the decision, after the entire pass, not at publication.
use super::*;

fn refresh(pass: u64, call: u64, moved: bool) -> Spent {
    Spent {
        pass: MS(pass),
        call: MS(call),
        refresh: true,
        moved,
        whole: true,
    }
}

// 488: discovery takes 10 ms of a 2500 ms wait. The two plain reads have
// identical costs. No scheduler slip or slow last call is needed.
fn replay(first: u64, cost: u64, changed: bool, left: u64) -> Next {
    let mut p = Pace::new(true);
    let mut remaining = MS(2490 - first);
    assert_eq!(
        p.next(remaining, BASE, refresh(first, first - cost + 2, false)),
        Next::Pass(PERIOD)
    );
    let read = Spent {
        call: MS(2),
        ..plain(MS(cost))
    };
    remaining -= PERIOD + read.pass;
    assert_eq!(p.next(remaining, BASE, read), Next::Pass(PERIOD));
    remaining -= PERIOD + read.pass;
    assert_eq!(remaining, MS(left));
    p.next(
        remaining,
        BASE,
        Spent {
            moved: changed,
            ..read
        },
    )
}

#[test]
fn a_moved_cut_can_still_afford_a_whole_pass_and_cushion() {
    assert_eq!(replay(400, 20, true, 50), Next::Pass(Duration::ZERO));
}

#[test]
fn a_minimum_sleep_would_cut_into_the_replacement_itself() {
    assert_eq!(replay(290, 60, true, 80), Next::Pass(Duration::ZERO));
}

#[test]
fn a_stable_pending_cut_can_poll_after_the_minimum_sleep() {
    assert_eq!(replay(411, 10, false, 59), Next::Pass(TAIL));
}

#[test]
fn stable_admission_needs_the_whole_pass_and_the_actual_wake_guard() {
    let stable = |left, work| Pace::new(true).next(MS(left), BASE, plain(MS(work)));
    assert_eq!(stable(59, 29), Next::Pass(TAIL));
    assert_eq!(stable(59, 30), Next::End(MS(59)));
    assert_eq!(stable(39, 1), Next::End(MS(39)));
    let Next::Pass(pause) = stable(40, 1) else {
        panic!("lost the last cheap poll");
    };
    assert_eq!(pause, TAIL);
    let budget = MS(40) - pause;
    assert!(may_start(budget));
    assert!(!may_start(budget - Duration::from_nanos(1)));
}

#[test]
fn a_first_plain_call_can_cost_more_or_less_than_refresh() {
    for first in [refresh(10, 2, true), refresh(706, 600, true)] {
        for left in [65, 95, 115] {
            let mut p = Pace::new(true);
            let Next::Pass(pause) = p.next(MS(left), BASE, first) else {
                panic!("no recheck: {first:?} {left}");
            };
            assert_eq!(pause, Duration::ZERO);
            // A 70 ms plain call, 15 ms other work. Even the call alone
            // cannot finish at 65; never give a late read more time.
            let budget = MS(left) - pause;
            let replacement = Spent {
                call: MS(70),
                ..moved(MS(85))
            };
            assert_eq!(budget.checked_sub(replacement.call).is_some(), left != 65);
            let rest = budget.saturating_sub(replacement.pass);
            assert_eq!(p.next(rest, BASE, replacement), Next::End(rest));
        }
    }
}

#[test]
fn alternating_rechecks_cannot_rearm_an_immediate_read() {
    let mut p = Pace::new(true);
    assert_eq!(
        p.next(MS(80), BASE, moved(MS(60))),
        Next::Pass(Duration::ZERO)
    );
    assert_eq!(p.next(MS(79), BASE, moved(MS(1))), Next::Pass(MS(48)));
    assert_eq!(p.next(MS(30), BASE, moved(MS(1))), Next::End(MS(30)));
}

#[test]
fn expiry_and_snapshots_never_gain_an_immediate_read() {
    for left in [0, 9] {
        assert_eq!(
            Pace::new(true).next(MS(left), BASE, moved(MS(1))),
            Next::End(MS(left))
        );
    }
    for spent in [plain(MS(1)), moved(MS(1))] {
        assert_eq!(
            Pace::new(false).next(MS(59), BASE, spent),
            Next::End(MS(59))
        );
        assert_eq!(Pace::new(false).next(MS(60), BASE, spent), Next::Pass(TAIL));
    }
}

#[test]
fn a_change_elsewhere_still_leaves_time_for_the_selected_result() {
    // Another file changed. The selected file publishes 15 ms later. A
    // 60 ms replacement still fits after the old pause and can see it.
    assert_eq!(replay(260, 60, true, 110), Next::Pass(TAIL));
}

#[test]
fn the_first_plain_estimate_is_for_one_call_not_one_per_page() {
    let mut p = Pace::new(true);
    assert_eq!(
        p.next(MS(162), BASE, refresh(730, 706, true)),
        Next::Pass(Duration::ZERO)
    );
    let mut many = Pace::new(true);
    assert_eq!(
        many.next(MS(2400), MS(1200), refresh(90, 66, true)),
        Next::Pass(MS(1200))
    );
}

#[test]
fn a_slow_refresh_does_not_spend_the_only_immediate_read_too_early() {
    let mut p = Pace::new(true);
    assert_eq!(
        p.next(MS(1730), BASE, refresh(760, 750, false)),
        Next::Pass(MS(865))
    );
    assert_eq!(
        p.next(MS(425), BASE, refresh(440, 430, true)),
        Next::Pass(TAIL)
    );
    assert_eq!(p.next(MS(355), BASE, plain(MS(40))), Next::Pass(MS(285)));
    assert_eq!(
        p.next(MS(45), BASE, moved(MS(25))),
        Next::Pass(Duration::ZERO)
    );
}

#[test]
fn a_last_stable_poll_can_move_and_still_get_one_fresh_read() {
    let starts = simulate(MS(60), BASE, |i| {
        if i == 0 { plain(MS(1)) } else { moved(MS(1)) }
    });
    assert_eq!(starts, [MS(60), MS(29), MS(28)]);
}

#[test]
fn a_slow_pass_does_not_make_an_ordinary_recheck_immediate() {
    assert_eq!(
        Pace::new(true).next(MS(4000), BASE, moved(MS(5000))),
        Next::Pass(BASE)
    );
    assert_eq!(
        Pace::new(false).next(MS(80), BASE, moved(MS(60))),
        Next::Pass(TAIL)
    );
}

#[test]
fn even_zero_cost_moving_cuts_stay_within_the_read_caps() {
    for (wait, cap) in [(2500, 8), (20_000, 44)] {
        for cost in [0, 1, 10, 70, 85] {
            let starts = simulate(MS(wait), BASE, |_| moved(MS(cost)));
            assert!(starts.len() <= cap, "{cost} {starts:?}");
        }
    }
}

#[test]
fn a_refresh_is_a_fallback_not_proof_of_a_cheap_plain_call() {
    let mut p = Pace::new(true);
    assert_eq!(
        p.next(MS(59), BASE, refresh(10, 2, false)),
        Next::Pass(TAIL)
    );
    assert_eq!(
        p.next(MS(0), BASE, plain(MS(85))),
        Next::End(Duration::ZERO)
    );
    let mut slow = Pace::new(true);
    assert_eq!(
        slow.next(MS(59), BASE, refresh(80, 72, false)),
        Next::End(MS(59))
    );
}
