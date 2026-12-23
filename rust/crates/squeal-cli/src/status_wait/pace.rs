//! When the next pass starts. This is the wait's one pacing owner. A wait
//! the agent asked for polls once a second (011 C6, row 011-42), whether
//! the last pass confirmed its cut or not. A snapshot keeps the 60 ms a
//! phase page cadence within its 750 ms. Many phase pages lengthen the
//! period, never the tail.
//!
//! A cut that moved during its own pass (its before and proof checkpoints
//! disagree, or the store changed under it) earns one fresh recheck at the
//! base cadence (beta.5 R6, 032-348). The recheck takes a new cut; it never
//! reuses the moved one. A recheck that moves again goes back to the
//! period, so a cut that keeps moving costs at most two passes a period.
//!
//! The deadline gets its own passes. When the next ordinary pass would not
//! finish before the deadline, the next one is planned to start with a
//! whole plain pass plus [`TAIL`] left. A pass after a refresh makes a
//! plain `Status` call in the refresh's place: its cost is the last plain
//! call measured. Until one is measured, the refresh call is only a
//! fallback estimate (a refresh can be faster or slower than a plain call),
//! so the first tail pass also starts no later than halfway through what is
//! left: it measures the plain call, and the last pass is planned on that.
//! If a reserve was overestimated, another pass follows on the same rule.
//!
//! In a wait's last period one moved-cut recheck can skip the pause
//! (032-489). Every other pass still sleeps at least [`TAIL`]. Even with
//! less than two `TAIL`s left, a cheap pass can fit after that sleep.
//! [`may_start`] checks the actual budget again after every wake.
use std::time::Duration;

/// 011 C6 (row 011-42): an agent-requested wait polls once a second.
pub(super) const PERIOD: Duration = Duration::from_secs(1);
/// Desired cushion beyond a tail pass's work and the minimum nonzero gap.
pub(super) const TAIL: Duration = Duration::from_millis(30);
/// The least budget a pass starts with, checked when it wakes.
pub(super) const MIN_BUDGET: Duration = Duration::from_millis(10);

/// One base interval for an unmeasured Status call, regardless of page count.
const FIRST_CALL: Duration = Duration::from_millis(60);

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// Sleep, then make another pass.
    Pass(Duration),
    /// Sleep to the deadline, then report this pass.
    End(Duration),
}

/// What a pass that did not end the wait cost, and what it saw.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Spent {
    /// The whole pass, its call included.
    pub pass: Duration,
    /// Its `Refresh` or `Status` call.
    pub call: Duration,
    /// The call was a refresh: the next pass makes a plain call instead.
    pub refresh: bool,
    /// Its cut moved under it: no proof either way.
    pub moved: bool,
}

pub(super) struct Pace {
    wait: bool,
    /// The last plain `Status` call measured.
    plain: Option<Duration>,
    /// The pass about to run is a recheck.
    rechecking: bool,
    /// A later ordinary pass must not rearm the immediate recheck.
    used_immediate: bool,
}

impl Pace {
    pub fn new(wait: bool) -> Self {
        Self {
            wait,
            plain: None,
            rechecking: false,
            used_immediate: false,
        }
    }
    /// After a pass that did not end the wait. `left` is the time to the
    /// deadline, `base` 60 ms a phase page.
    pub fn next(&mut self, left: Duration, base: Duration, spent: Spent) -> Next {
        if !spent.refresh {
            self.plain = Some(spent.call);
        }
        let period = if self.wait { PERIOD.max(base) } else { base };
        // The next pass in full: this one's other work and a plain call.
        let call = self.plain.unwrap_or(spent.call);
        let other = spent.pass.saturating_sub(spent.call);
        let work = other + call;
        let mut reserve = work + TAIL;
        if self.plain.is_none() {
            reserve = reserve.max(left / 2);
        }
        let reserve = reserve.min(period);
        let recheck = spent.moved && !std::mem::take(&mut self.rechecking);
        let gap = if recheck { base.min(period) } else { period };
        self.rechecking = recheck;
        let pause = if left > gap + reserve {
            gap
        } else {
            left.saturating_sub(reserve).max(TAIL)
        };
        let budget = left.saturating_sub(pause);
        // Keep a useful pause: the cut may have moved for another file.
        // Before the first plain sample, neither a cheap nor a blocked
        // Refresh predicts Status. Allow one call and cushion after base.
        let tight = match self.plain {
            Some(_) => budget < TAIL || budget <= work,
            None => left <= base + other + FIRST_CALL + TAIL,
        };
        if self.wait
            && recheck
            && !self.used_immediate
            && left <= period
            && tight
            && may_start(left)
        {
            self.used_immediate = true;
            return Next::Pass(Duration::ZERO);
        }
        // Keep the old chance after an overestimate. Below that budget,
        // require room for both the measured pass and the wake guard.
        if budget >= TAIL || (self.wait && budget >= work && may_start(budget)) {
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
#[path = "pace_tests.rs"]
mod tests;
