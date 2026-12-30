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
//! A named wait can fit one extra deadline read after a recheck also
//! moved. It keeps the old launch target for a later publication (032-512).
//!
//! In a wait's last period one moved-cut recheck can skip the pause
//! (032-489). Every other pass still sleeps at least [`TAIL`]. Even with
//! less than two `TAIL`s left, a cheap pass can fit after that sleep.
//! [`may_start`] checks the actual budget again after every wake.
//!
//! A named wait keeps the least that a whole look has cost in this call
//! (032-1207). It neither plans nor starts a look with less time than that:
//! the look would only lose its proof at the deadline. A look that stopped
//! before its proof says nothing about that cost, and the recheck of a moved
//! cut keeps its own rules. The first look, with its refresh, can lower that
//! measure, so that one slow plain look does not leave out the later ones.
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
    /// The daemon answered all of it, the proof too: a whole look costs so much.
    pub whole: bool,
}

struct NamedTail {
    remaining: u64,
    moved: bool,
    /// Original launch target expressed as time left, not time to sleep.
    target: Option<Duration>,
}

impl NamedTail {
    fn count_pass(&mut self, moved: bool) -> u64 {
        // Count from the first pass, but don't change steady polling.
        self.remaining = self.remaining.saturating_sub(1);
        self.moved |= moved;
        if self.moved { self.remaining } else { u64::MAX }
    }
}

pub(super) struct Pace {
    named: Option<NamedTail>,
    wait: bool,
    /// The last plain `Status` call measured.
    plain: Option<Duration>,
    /// The pass about to run is a recheck.
    rechecking: bool,
    /// A later ordinary pass must not rearm the immediate recheck.
    used_immediate: bool,
    /// The fastest whole look so far, its plain call included.
    least: Option<Duration>,
    /// The same of the first one, with its refresh. It alone rules out nothing.
    first: Option<Duration>,
    /// What the next look needs at least, if that is known and holds for it.
    needs: Option<Duration>,
}

impl Pace {
    pub fn new(wait: bool) -> Self {
        Self {
            named: None,
            wait,
            plain: None,
            rechecking: false,
            used_immediate: false,
            least: None,
            first: None,
            needs: None,
        }
    }

    pub fn named(wait: Duration) -> Self {
        // Two reads per full second plus four deadline reads. Count the
        // requested wait, not what remains after startup or discovery.
        // Even a short wait can need a cheap shot after an overestimate
        // and an immediate recheck. Keep eight as a ceiling, not a quota.
        let named = NamedTail {
            remaining: wait.as_secs().saturating_mul(2).saturating_add(4).max(8),
            moved: false,
            target: None,
        };
        Self {
            named: Some(named),
            ..Self::new(true)
        }
    }

    /// After a pass that did not end the wait. `left` is the time to the
    /// deadline, `base` 60 ms a phase page.
    pub fn next(&mut self, left: Duration, base: Duration, spent: Spent) -> Next {
        if self.named.is_some() && spent.whole {
            let least = if spent.refresh {
                &mut self.first
            } else {
                &mut self.least
            };
            *least = Some(least.map_or(spent.pass, |l| l.min(spent.pass)));
        }
        let least = self.least.map(|l| self.first.map_or(l, |f| l.min(f)));
        self.needs = least.filter(|_| !spent.moved);
        match self.plan(left, base, spent) {
            Next::Pass(pause) if !self.may_start(left.saturating_sub(pause)) => Next::End(left),
            next => next,
        }
    }

    /// Whether the planned look can still finish, checked when it wakes.
    pub fn may_start(&self, left: Duration) -> bool {
        may_start(left) && self.needs.is_none_or(|needs| left >= needs)
    }

    fn plan(&mut self, left: Duration, base: Duration, spent: Spent) -> Next {
        if !spent.refresh {
            self.plain = Some(spent.call);
        }
        let period = if self.wait { PERIOD.max(base) } else { base };
        // The next pass in full: this one's other work and a plain call.
        let call = self.plain.unwrap_or(spent.call);
        let other = spent.pass.saturating_sub(spent.call);
        let needs = self.needs.unwrap_or_default();
        let work = (other + call).max(needs);
        let mut reserve = work + TAIL;
        if self.plain.is_none() {
            reserve = reserve.max(left / 2);
        }
        let mut reserve = reserve.min(period);
        if !needs.is_zero() {
            reserve = reserve.max(needs + TAIL);
        }
        let remaining = self
            .named
            .as_mut()
            .map_or(u64::MAX, |tail| tail.count_pass(spent.moved));
        if remaining == 0 {
            return Next::End(left);
        }
        if let Some(target) = self.named.as_mut().and_then(|tail| tail.target.take()) {
            // An inconclusive extra read (even a moved one) gets no new
            // recheck. Keep the old start unless the minimum gap precludes it.
            return self.after_pause(left, left.saturating_sub(target).max(TAIL), work);
        }
        let repeated = spent.moved && self.rechecking;
        let recheck = spent.moved && !repeated;
        let gap = if recheck { base.min(period) } else { period };
        self.rechecking = recheck;
        let pause = if left > gap + reserve {
            gap
        } else {
            left.saturating_sub(reserve).max(TAIL)
        };
        let budget = left.saturating_sub(pause);
        if repeated
            && !spent.refresh
            && remaining >= 3
            && left >= period
            && budget < reserve + TAIL
            && let Some(tail) = &mut self.named
        {
            // A full gap loses a measured slot. Leave one cushion for work
            // variance, one for wake slip and one for the mandatory gap.
            // Both launches in the final second: this cannot rearm.
            let advance = work + 3 * TAIL;
            if budget + advance <= PERIOD && pause >= advance + TAIL {
                tail.target = Some(budget);
                return Next::Pass(pause - advance);
            }
        }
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
        // Spend the final slot near expiry, not a base gap from now.
        let pause = if remaining == 1 {
            left.saturating_sub(reserve).max(TAIL)
        } else {
            pause
        };
        self.after_pause(left, pause, work)
    }

    fn after_pause(&self, left: Duration, pause: Duration, work: Duration) -> Next {
        let budget = left.saturating_sub(pause);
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
