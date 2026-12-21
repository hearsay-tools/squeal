//! When the next pass starts. A wait the agent asked for polls once a
//! second (011 C6, row 011-42), whether the last pass confirmed its cut or
//! not: a refused or moving cut is no reason to look again sooner. A plain
//! snapshot keeps the 60 ms a phase page cadence within its 750 ms. Many
//! phase pages lengthen the period, never the tail.
//!
//! The deadline gets its own passes. When the next ordinary pass would not
//! finish before the deadline, the next one is planned to start with the
//! last pass's own work plus [`TAIL`] left. If that work was overestimated,
//! another pass follows on the same rule. Tail passes are at least [`TAIL`]
//! apart, so a cheap pass cannot spin. After each sleep the time actually
//! left is checked again ([`may_start`]): a wake late by up to
//! `TAIL - MIN_BUDGET` still makes its pass, and a CLI that wakes later
//! keeps its last evidence instead of starting a pass with almost no
//! budget. The wait ends when less than two [`TAIL`]s are left.
use std::time::Duration;

/// 011 C6 (row 011-42): an agent-requested wait polls once a second.
pub(super) const PERIOD: Duration = Duration::from_secs(1);
/// Planned budget beyond a tail pass's own work, and the least gap between
/// tail passes. It absorbs scheduler slip before the last read.
pub(super) const TAIL: Duration = Duration::from_millis(30);
/// The least budget a pass starts with, checked when it wakes.
pub(super) const MIN_BUDGET: Duration = Duration::from_millis(10);

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// Sleep, then make another pass.
    Pass(Duration),
    /// Sleep to the deadline, then report this pass.
    End(Duration),
}

pub(super) struct Pace {
    wait: bool,
}

impl Pace {
    pub fn new(wait: bool) -> Self {
        Self { wait }
    }
    /// After a pass that did not end the wait. `left` is the time to the
    /// deadline, `base` 60 ms a phase page, `work` the pass's repeatable
    /// cost (a blocking refresh is not repeated, so it is not counted).
    pub fn next(&self, left: Duration, base: Duration, work: Duration) -> Next {
        let period = if self.wait { PERIOD.max(base) } else { base };
        let reserve = (work + TAIL).min(period);
        let pause = if left > period + reserve {
            period
        } else {
            left.saturating_sub(reserve).max(TAIL)
        };
        if left.saturating_sub(pause) >= TAIL {
            Next::Pass(pause)
        } else {
            Next::End(left)
        }
    }
}

/// A pass starts only with at least [`MIN_BUDGET`] left.
pub(super) fn may_start(left: Duration) -> bool {
    left >= MIN_BUDGET
}

#[cfg(test)]
mod tests {
    use super::*;
    const MS: fn(u64) -> Duration = Duration::from_millis;
    const BASE: Duration = Duration::from_millis(60);

    #[test]
    fn a_wait_polls_once_a_second_whatever_the_pass_cost() {
        let p = Pace::new(true);
        assert_eq!(p.next(MS(60_000), BASE, MS(5)), Next::Pass(PERIOD));
        assert_eq!(p.next(MS(60_000), BASE, MS(900)), Next::Pass(PERIOD));
        // Many phase pages: the page cost sets a longer period.
        assert_eq!(p.next(MS(60_000), MS(1_200), MS(5)), Next::Pass(MS(1_200)));
    }

    #[test]
    fn a_snapshot_keeps_the_base_cadence() {
        let p = Pace::new(false);
        assert_eq!(p.next(MS(700), BASE, MS(30)), Next::Pass(BASE));
    }

    // 900 ms left and a result 100 ms later: a pass close to the deadline,
    // not a sleep through it.
    #[test]
    fn the_tail_gets_a_pass_with_budget_then_ends() {
        let p = Pace::new(true);
        assert_eq!(p.next(MS(900), BASE, MS(40)), Next::Pass(MS(830)));
        assert_eq!(p.next(MS(30), BASE, MS(40)), Next::End(MS(30)));
        assert_eq!(p.next(MS(59), BASE, MS(1)), Next::End(MS(59)));
        assert_eq!(p.next(MS(60), BASE, MS(1)), Next::Pass(MS(30)));
    }

    // Zero measured work must not end the wait with time left.
    #[test]
    fn zero_work_still_plans_a_last_read() {
        let p = Pace::new(true);
        assert_eq!(p.next(MS(900), BASE, MS(0)), Next::Pass(MS(870)));
        assert_eq!(p.next(MS(30), BASE, MS(0)), Next::End(MS(30)));
    }

    // Review of c38ea0785e: a cheap pass plans to wake 31 ms before the
    // deadline. A wake 1 to 5 ms late still makes the read; a wake past the
    // cushion keeps the cut.
    #[test]
    fn a_slightly_late_wake_still_makes_the_last_read() {
        let p = Pace::new(true);
        let Next::Pass(pause) = p.next(MS(900), BASE, MS(1)) else {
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
        let p = Pace::new(true);
        let pages = MS(1_200);
        assert_eq!(p.next(MS(1_200), pages, MS(40)), Next::Pass(MS(1_130)));
        assert_eq!(p.next(MS(70), pages, MS(40)), Next::Pass(MS(30)));
        assert_eq!(p.next(MS(40), pages, MS(40)), Next::End(MS(40)));
    }

    #[test]
    fn a_slow_pass_starts_the_last_pass_earlier_but_within_one_period() {
        let p = Pace::new(true);
        assert_eq!(p.next(MS(1_300), BASE, MS(300)), Next::Pass(MS(970)));
        // Never reserve more than one period, and never sleep past the end.
        assert_eq!(p.next(MS(1_500), BASE, MS(5_000)), Next::Pass(MS(500)));
        // Less than the reserve left: the least gap, not an immediate pass.
        assert_eq!(p.next(MS(300), BASE, MS(5_000)), Next::Pass(TAIL));
    }

    // Review of bb54647c2b: 900 ms left after a 900 ms pass, then a 5 ms
    // pass. The overestimate must not end the wait 895 ms early.
    #[test]
    fn a_slow_pass_then_a_fast_one_looks_again_near_the_deadline() {
        let p = Pace::new(true);
        assert_eq!(p.next(MS(900), BASE, MS(900)), Next::Pass(TAIL));
        assert_eq!(p.next(MS(865), BASE, MS(5)), Next::Pass(MS(830)));
        assert_eq!(p.next(MS(30), BASE, MS(5)), Next::End(MS(30)));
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
                        let p = Pace::new(true);
                        let mut left = start;
                        let mut passes = 0;
                        let mut i = 0;
                        loop {
                            let work = MS(works[i % works.len()]).min(left);
                            left -= work;
                            i += 1;
                            match p.next(left, base, work) {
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
}
