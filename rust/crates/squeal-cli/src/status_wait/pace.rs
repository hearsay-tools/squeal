//! When the next pass starts. A wait the agent asked for polls once a
//! second (011 C6, row 011-42), whether the last pass confirmed its cut or
//! not: a refused or moving cut is no reason to look again sooner. A plain
//! snapshot keeps the 60 ms a phase page cadence within its 750 ms.
//!
//! The deadline gets its own passes. When the next ordinary pass would not
//! finish before the deadline, the next one starts early enough to leave
//! the last pass's own work plus one base interval. If that work was
//! overestimated, another pass follows on the same rule. In the tail, passes
//! are at least one base interval apart, so a cheap pass cannot spin. A
//! pass starts only with more than one base interval left, checked again
//! after each sleep (`may_start`): a CLI that wakes late keeps its last
//! evidence instead of starting a pass with almost no budget. The wait then
//! ends within two base intervals of its deadline.
use std::time::Duration;

/// 011 C6 (row 011-42): an agent-requested wait polls once a second.
pub(super) const PERIOD: Duration = Duration::from_secs(1);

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
        let reserve = (work + base).min(period);
        let pause = if left > period + reserve {
            period
        } else {
            left.saturating_sub(reserve).max(base)
        };
        if may_start(left.saturating_sub(pause), base) {
            Next::Pass(pause)
        } else {
            Next::End(left)
        }
    }
}

/// A pass needs more than one base interval of budget to start.
pub(super) fn may_start(left: Duration, base: Duration) -> bool {
    left > base
}

#[cfg(test)]
mod tests {
    use super::*;
    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn a_wait_polls_once_a_second_whatever_the_pass_cost() {
        let p = Pace::new(true);
        assert_eq!(p.next(MS(60_000), MS(60), MS(5)), Next::Pass(PERIOD));
        assert_eq!(p.next(MS(60_000), MS(60), MS(900)), Next::Pass(PERIOD));
        // Many phase pages: the page cost sets a longer period.
        assert_eq!(p.next(MS(60_000), MS(1_200), MS(5)), Next::Pass(MS(1_200)));
    }

    #[test]
    fn a_snapshot_keeps_the_base_cadence() {
        let p = Pace::new(false);
        assert_eq!(p.next(MS(700), MS(60), MS(30)), Next::Pass(MS(60)));
    }

    // 900 ms left and a result 100 ms later: a last pass close to the
    // deadline, not a sleep through it.
    #[test]
    fn the_tail_gets_a_last_pass_with_budget_then_ends() {
        let p = Pace::new(true);
        assert_eq!(p.next(MS(900), MS(60), MS(40)), Next::Pass(MS(800)));
        assert_eq!(p.next(MS(95), MS(60), MS(40)), Next::End(MS(95)));
    }

    #[test]
    fn a_slow_pass_starts_the_last_pass_earlier_but_within_one_period() {
        let p = Pace::new(true);
        assert_eq!(p.next(MS(1_300), MS(60), MS(300)), Next::Pass(MS(940)));
        let p = Pace::new(true);
        // Never reserve more than one period, and never sleep past the end.
        assert_eq!(p.next(MS(1_500), MS(60), MS(5_000)), Next::Pass(MS(500)));
        let p = Pace::new(true);
        // Less than the reserve left: one base interval, not an immediate pass.
        assert_eq!(p.next(MS(300), MS(60), MS(5_000)), Next::Pass(MS(60)));
    }

    #[test]
    fn no_pass_starts_without_more_than_one_base_interval_of_budget() {
        let p = Pace::new(true);
        assert_eq!(p.next(MS(60), MS(60), MS(1)), Next::End(MS(60)));
        assert_eq!(p.next(MS(0), MS(60), MS(1)), Next::End(MS(0)));
        assert_eq!(p.next(MS(120), MS(60), MS(1)), Next::End(MS(120)));
        assert!(!may_start(MS(60), MS(60)) && may_start(MS(61), MS(60)));
    }

    // Review of bb54647c2b: 900 ms left after a 900 ms pass, then a 5 ms
    // pass. The overestimate must not end the wait 895 ms early.
    #[test]
    fn a_slow_pass_then_a_fast_one_looks_again_near_the_deadline() {
        let p = Pace::new(true);
        assert_eq!(p.next(MS(900), MS(60), MS(900)), Next::Pass(MS(60)));
        assert_eq!(p.next(MS(835), MS(60), MS(5)), Next::Pass(MS(770)));
        assert_eq!(p.next(MS(60), MS(60), MS(5)), Next::End(MS(60)));
    }

    // Simulated tails: whatever each pass costs, tail passes are at least one
    // base interval apart, each starts with more than one base interval
    // left, and the wait ends within two of its deadline.
    #[test]
    fn the_tail_never_spins_and_ends_close_to_the_deadline() {
        let base = MS(60);
        for works in [
            [900u64, 5, 5, 5],
            [5, 5, 5, 5],
            [300, 1, 300, 1],
            [40, 40, 40, 40],
        ] {
            for start in [MS(900), MS(1_100), MS(2_500)] {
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
                            assert!(pause >= base, "{works:?} {start:?}: {pause:?}");
                            left -= pause;
                            assert!(may_start(left, base), "{works:?} {start:?}");
                            passes += 1;
                            assert!(passes <= 50, "{works:?} {start:?} spins");
                        }
                        Next::End(rest) => {
                            assert!(rest <= base * 2, "{works:?} {start:?}: {rest:?}");
                            break;
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_wait_shorter_than_one_period_still_gets_its_last_pass() {
        let p = Pace::new(true);
        assert_eq!(p.next(MS(700), MS(60), MS(20)), Next::Pass(MS(620)));
        assert_eq!(p.next(MS(70), MS(60), MS(20)), Next::End(MS(70)));
    }
}
