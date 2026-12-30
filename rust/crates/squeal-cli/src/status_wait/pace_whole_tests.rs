//! 032-1207: a look that the measured time says cannot finish is not started.
use super::*;

/// Not ready: it stopped before its proof.
fn cut_off(work: Duration) -> Spent {
    Spent {
        whole: false,
        ..plain(work)
    }
}

// Run 52729409138: 167 ms left after a proved look of 226 ms, three phase
// pages. The next look started with 137 ms and lost its proof at the end.
#[test]
fn a_look_that_cannot_finish_is_not_planned() {
    let mut p = Pace::named(MS(60_000));
    assert_eq!(p.next(MS(167), MS(180), plain(MS(226))), Next::End(MS(167)));
    // The machine's own measure: the same time is enough for a faster one.
    let mut p = Pace::named(MS(60_000));
    assert_eq!(p.next(MS(167), MS(180), plain(MS(137))), Next::Pass(TAIL));
}

#[test]
fn a_late_wake_does_not_start_it_either() {
    let mut p = Pace::named(MS(60_000));
    assert_eq!(p.next(MS(900), BASE, plain(MS(200))), Next::Pass(MS(670)));
    assert!(p.may_start(MS(230)) && p.may_start(MS(200)));
    assert!(!p.may_start(MS(199)));
}

#[test]
fn a_cheap_look_without_a_proof_does_not_lower_the_measure() {
    let mut p = Pace::named(MS(60_000));
    assert_eq!(p.next(MS(5_000), BASE, plain(MS(200))), Next::Pass(PERIOD));
    // Reserve a whole look, not the 20 ms of the one that was cut off.
    assert_eq!(p.next(MS(900), BASE, cut_off(MS(20))), Next::Pass(MS(670)));
    // And do not try every 30 ms until the end.
    assert_eq!(p.next(MS(210), BASE, cut_off(MS(20))), Next::End(MS(210)));
}

#[test]
fn without_a_whole_look_nothing_is_ruled_out() {
    let mut p = Pace::named(MS(60_000));
    let slow = Spent {
        refresh: true,
        ..plain(MS(226))
    };
    assert!(matches!(p.next(MS(167), BASE, slow), Next::Pass(_)));
    assert!(matches!(
        p.next(MS(167), BASE, cut_off(MS(226))),
        Next::Pass(_)
    ));
}

#[test]
fn one_slow_look_does_not_end_the_polling() {
    let mut p = Pace::named(MS(60_000));
    assert_eq!(p.next(MS(5_000), BASE, plain(MS(5))), Next::Pass(PERIOD));
    assert_eq!(p.next(MS(900), BASE, plain(MS(900))), Next::Pass(TAIL));
    assert_eq!(p.next(MS(865), BASE, plain(MS(5))), Next::Pass(MS(830)));
}

// One plain look took 1.1 s, but the first one, with its refresh, 20 ms.
#[test]
fn one_slow_plain_look_is_no_measure_beside_a_fast_first_one() {
    let mut p = Pace::named(MS(60_000));
    let first = Spent {
        refresh: true,
        ..plain(MS(20))
    };
    assert_eq!(p.next(MS(5_000), BASE, first), Next::Pass(PERIOD));
    assert_eq!(p.next(MS(700), BASE, plain(MS(1_100))), Next::Pass(TAIL));
    assert!(p.may_start(MS(600)) && !p.may_start(MS(19)));
}

// Its reserve used to end at one period, so it started too late to finish.
#[test]
fn a_look_longer_than_a_period_still_gets_its_time() {
    let mut p = Pace::named(MS(60_000));
    assert_eq!(
        p.next(MS(1_900), BASE, plain(MS(1_200))),
        Next::Pass(MS(670))
    );
}

#[test]
fn a_moved_cut_and_a_wait_without_paths_keep_their_rules() {
    let mut p = Pace::named(MS(60_000));
    assert_eq!(
        p.next(MS(167), BASE, moved(MS(226))),
        Next::Pass(Duration::ZERO)
    );
    assert!(p.may_start(MS(167)));
    let mut p = Pace::new(true);
    assert_eq!(p.next(MS(167), BASE, plain(MS(226))), Next::Pass(TAIL));
}
