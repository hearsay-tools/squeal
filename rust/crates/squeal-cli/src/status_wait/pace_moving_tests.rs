//! 032-511/513. Times are CLI-relative, including work after the proof RPC.
use super::*;

fn recheck(left: Duration, work: Duration) -> (Pace, Duration) {
    let mut pace = Pace::named(MS(2500));
    assert_eq!(
        pace.next(left + BASE + work, BASE, moved(MS(82))),
        Next::Pass(BASE)
    );
    let Next::Pass(pause) = pace.next(left, BASE, moved(work)) else {
        panic!("lost the deadline read");
    };
    (pace, pause)
}

#[test]
fn a_moved_recheck_leaves_room_through_the_marker_and_decision() {
    // Move at 1240, sleep 60, recheck costs 84. R9 sleeps another 1000,
    // wakes 5 late, finishes the RPC at 2498 and the local marker at 2500.
    for left in [1116, 1115, 1114, 1113] {
        let (_, pause) = recheck(MS(left), MS(84));
        let start = MS(2500 - left) + pause + MS(5);
        assert!(start >= MS(1500) && pause >= TAIL);
        assert!(start + MS(111) < MS(2500), "start {start:?}");
    }
}

#[test]
fn an_earlier_pending_or_moved_read_keeps_the_later_publication() {
    for spent in [plain(MS(84)), moved(MS(84)), plain(MS(111)), moved(MS(111))] {
        let (mut pace, pause) = recheck(MS(1116), MS(84));
        let early = MS(1384) + pause;
        let done = early + spent.pass;
        assert!(done + TAIL <= MS(2384), "no earlier slot: {done:?}");
        let Next::Pass(gap) = pace.next(MS(2500) - done, BASE, spent) else {
            panic!("lost the later read");
        };
        // Selection opens at +74 (70 Status), before/proof +78/+81. A
        // publication at 2457 crosses a pass at 2382, not the old 2384.
        let later = done + gap;
        assert_eq!(later, MS(2384));
        assert!(later + MS(74) > MS(2457));
        assert!(later + MS(84) < MS(2500));
    }
}

#[test]
fn changing_costs_do_not_buy_unbounded_moving_reads() {
    for costs in [
        [1, 1, 1, 120, 70, 70, 27, 1, 1],
        [1, 1, 1, 120, 1, 60, 45, 1, 1],
        // At 1288 the old launch leaves 212, just 17 above reserve.
        // This time both the earlier read and the cap can be needed.
        [1, 1, 1, 165, 1, 60, 30, 1, 1],
    ] {
        let starts = simulate(MS(2500), BASE, |i| moved(MS(*costs.get(i).unwrap_or(&1))));
        assert!(starts.len() <= 8, "{starts:?}");
    }
}

#[test]
fn a_whole_extra_slot_is_for_the_last_period_only() {
    for (left, early) in [
        (999, false),
        (1000, true),
        (1001, true),
        (1143, true),
        (1144, false),
        (1145, false),
    ] {
        let (_, pause) = recheck(MS(left), MS(84));
        let normal = PERIOD.min(MS(left - 114));
        assert_eq!(pause < normal, early, "{left}: {pause:?}");
        assert!(pause >= TAIL);
    }
    for mut pace in [Pace::new(false), Pace::new(true)] {
        let read = moved(MS(84));
        assert_eq!(pace.next(MS(1260), BASE, read), Next::Pass(BASE));
        let gap = if pace.wait { PERIOD } else { BASE };
        assert_eq!(pace.next(MS(1116), BASE, read), Next::Pass(gap));
    }
}

#[test]
fn the_late_read_is_pinned_despite_an_overestimate_or_wake_slip() {
    for work in [1, 84, 111] {
        for slip in [0, 5] {
            let (mut pace, pause) = recheck(MS(1116), MS(84));
            let left = MS(1116 - work - slip) - pause;
            let Next::Pass(gap) = pace.next(left, BASE, moved(MS(work))) else {
                panic!("lost the later read");
            };
            assert!(gap >= TAIL);
            assert_eq!(left - gap, MS(116));
        }
    }
}

#[test]
fn steady_named_waits_keep_the_old_polling_rule() {
    let mut named = Pace::named(MS(940));
    let mut ordinary = Pace::new(true);
    for (left, cost) in [(900, 40), (30, 40), (59, 1), (60, 1)] {
        let spent = plain(MS(cost));
        assert_eq!(
            named.next(MS(left), BASE, spent),
            ordinary.next(MS(left), BASE, spent)
        );
    }
    for total in [900, 999, 1000, 1001, 2499, 2500, 20_000] {
        let starts = simulate(MS(total), BASE, |_| plain(MS(5)));
        for pair in starts.windows(2) {
            assert!(
                pair[0] - pair[1] == PERIOD + MS(5) || pair[1] <= MS(35),
                "{starts:?}"
            );
        }
        assert!(starts.len() as u64 <= total / 1000 + 2);
    }
}

#[test]
fn a_late_first_move_keeps_the_urgent_recheck() {
    for wait in [999, 1000, 1001, 2500, 20_000] {
        let mut pace = Pace::named(MS(wait));
        let mut left = MS(wait);
        while left > MS(1100) {
            left -= MS(5);
            assert_eq!(pace.next(left, BASE, plain(MS(5))), Next::Pass(PERIOD));
            left -= PERIOD;
        }
        assert_eq!(
            pace.next(MS(50), BASE, moved(left - MS(50))),
            Next::Pass(Duration::ZERO)
        );
        assert_eq!(pace.next(MS(9), BASE, plain(MS(41))), Next::End(MS(9)));
    }
}

#[test]
fn a_variable_long_wait_has_one_advance_and_one_immediate_at_most() {
    // 17 ordinary pairs, then a short first move and a slow recheck.
    let starts = simulate(MS(20_000), BASE, |i| {
        moved(MS(match i {
            35 => 420,
            37 => 70,
            38 => 40,
            _ => 1,
        }))
    });
    assert_eq!(starts[36], MS(975));
    assert_eq!(starts[37], MS(465));
    assert!(starts.len() <= 44, "{starts:?}");
}

#[test]
fn a_short_overestimate_keeps_the_old_last_chance_after_an_urgent_read() {
    for wait in [999, 1000, 1001] {
        let costs = [180, 350, 200, 1, 1];
        let starts = simulate(MS(wait), BASE, |i| moved(MS(costs[i])));
        assert_eq!(
            starts,
            [
                MS(wait),
                MS(wait - 240),
                MS(wait.min(1000) - 620),
                MS(wait.min(1000) - 820),
                MS(31)
            ]
        );
        let mut original = Pace::new(true);
        for (i, pair) in starts.windows(2).enumerate() {
            let left = pair[0] - MS(costs[i]);
            assert_eq!(
                original.next(left, BASE, moved(MS(costs[i]))),
                Next::Pass(left - pair[1])
            );
        }
    }
}
