//! When the next pass starts. A wait the agent asked for polls once a
//! second (011 C6, row 011-42), whether the last pass confirmed its cut or
//! not: a refused or moving cut is no reason to look again sooner. A plain
//! snapshot keeps the 60 ms a phase page cadence within its 750 ms.
//!
//! The deadline gets its own pass. When the next ordinary pass would not
//! finish before the deadline, one last pass starts early enough to finish
//! with budget left: its start leaves the last pass's own work plus one
//! base interval. The blind tail after it is no longer than before. No
//! RPC is started with zero budget.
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
    last: bool,
}

impl Pace {
    pub fn new(wait: bool) -> Self {
        Self { wait, last: false }
    }
    /// After a pass that did not end the wait. `left` is the time to the
    /// deadline, `base` 60 ms a phase page, `work` the pass's repeatable
    /// cost (a blocking refresh is not repeated, so it is not counted).
    pub fn next(&mut self, left: Duration, base: Duration, work: Duration) -> Next {
        if self.last || left <= base {
            return Next::End(left);
        }
        let period = if self.wait { PERIOD.max(base) } else { base };
        let reserve = (work + base).min(period);
        if left > period + reserve {
            return Next::Pass(period);
        }
        self.last = true;
        Next::Pass(left.saturating_sub(reserve))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn a_wait_polls_once_a_second_whatever_the_pass_cost() {
        let mut p = Pace::new(true);
        assert_eq!(p.next(MS(60_000), MS(60), MS(5)), Next::Pass(PERIOD));
        assert_eq!(p.next(MS(60_000), MS(60), MS(900)), Next::Pass(PERIOD));
        // Many phase pages: the page cost sets a longer period.
        assert_eq!(p.next(MS(60_000), MS(1_200), MS(5)), Next::Pass(MS(1_200)));
    }

    #[test]
    fn a_snapshot_keeps_the_base_cadence() {
        let mut p = Pace::new(false);
        assert_eq!(p.next(MS(700), MS(60), MS(30)), Next::Pass(MS(60)));
    }

    // 900 ms left and a result 100 ms later: a last pass close to the
    // deadline, not a sleep through it.
    #[test]
    fn the_tail_gets_a_last_pass_with_budget_then_ends() {
        let mut p = Pace::new(true);
        assert_eq!(p.next(MS(900), MS(60), MS(40)), Next::Pass(MS(800)));
        assert_eq!(p.next(MS(95), MS(60), MS(40)), Next::End(MS(95)));
    }

    #[test]
    fn a_slow_pass_starts_the_last_pass_earlier_but_within_one_period() {
        let mut p = Pace::new(true);
        assert_eq!(p.next(MS(1_300), MS(60), MS(300)), Next::Pass(MS(940)));
        let mut p = Pace::new(true);
        // Never reserve more than one period, and never sleep past the end.
        assert_eq!(p.next(MS(1_500), MS(60), MS(5_000)), Next::Pass(MS(500)));
        let mut p = Pace::new(true);
        assert_eq!(p.next(MS(300), MS(60), MS(5_000)), Next::Pass(MS(0)));
    }

    #[test]
    fn no_pass_starts_inside_one_base_interval_of_the_deadline() {
        let mut p = Pace::new(true);
        assert_eq!(p.next(MS(60), MS(60), MS(1)), Next::End(MS(60)));
        assert_eq!(p.next(MS(0), MS(60), MS(1)), Next::End(MS(0)));
    }

    #[test]
    fn a_wait_shorter_than_one_period_still_gets_its_last_pass() {
        let mut p = Pace::new(true);
        assert_eq!(p.next(MS(700), MS(60), MS(20)), Next::Pass(MS(620)));
        assert_eq!(p.next(MS(70), MS(60), MS(20)), Next::End(MS(70)));
    }
}
