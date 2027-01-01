//! 032-1034. While a whole project runs, each result would have the scores of all
//! files judged again. As in stable (`coverage/pace.ts`), a pass gives time back:
//! the results and records that come during it and in the time after it share the
//! next one. An edit and its result, a question and the end of the runs do not wait.
//!
//! 032-1305. An edit can reach hundreds of tests. Their results wait too, but only
//! a little, as each may be the last that a finding of that edit needs.
use super::*;
use squeal_engine::assembly::Haste;
use std::time::Instant;

/// So many times what the last pass took, as the runs wait for each other
/// (`assembly/gather.rs`), at least and at most this.
const ROUNDS: u32 = 3;
const LEAST: Duration = Duration::from_millis(400);
const LONGEST: Duration = Duration::from_secs(5);
/// What waits only a little ends that time.
const SOON: Duration = LEAST;

/// What the worker says of its last pass.
#[derive(Clone, Copy, Default)]
pub(super) struct Past {
    /// The pass it was given last has answered.
    pub answered: bool,
    pub ended: Option<Instant>,
    pub took: Duration,
}
impl Past {
    fn rests(&self, now: Instant) -> bool {
        let rest = (self.took * ROUNDS).clamp(LEAST, LONGEST);
        (self.ended).is_some_and(|at| now.saturating_duration_since(at) < rest)
    }
}

#[derive(Default)]
pub(super) struct Pace {
    /// The most of the results and records that came since the last pass.
    haste: Haste,
    /// The first of `Haste::Soon` among them.
    soon: Option<Instant>,
    /// Commits of the helper with such a record, and with one for now.
    records: [u64; 2],
    /// Something new waits for the next pass.
    pub waits: bool,
}
impl Pace {
    pub fn result(&mut self, run: Haste) {
        self.haste = self.haste.max(run);
        if run == Haste::Soon {
            self.soon.get_or_insert_with(Instant::now);
        }
    }
    pub fn records(&mut self, saved: [u64; 2]) {
        let before = std::mem::replace(&mut self.records, saved);
        for (i, haste) in [Haste::Soon, Haste::Now].into_iter().enumerate() {
            if before[i] != saved[i] {
                self.result(haste);
            }
        }
    }
    pub fn pauses(&self, e: &WorktreeEngine, past: Past) -> bool {
        !e.asked() && e.goes_on() && self.lets(past, Instant::now())
    }
    /// While runs go on and nobody asks. A pass that runs is not cut for what
    /// waits a little, or many such results in a row would let none end.
    fn lets(&self, past: Past, now: Instant) -> bool {
        let waited = self.soon.map(|at| now.saturating_duration_since(at));
        let within = |most| waited.is_none_or(|time| time < most);
        self.haste != Haste::Now
            && match past.answered {
                true => past.rests(now) && within(SOON),
                false => within(LONGEST),
            }
    }
    pub fn why(&self, past: Past) -> String {
        format!("haste={} soon={:?} answered={} ended={:?} took={:?}", match self.haste { Haste::None => "none", Haste::Soon => "soon", Haste::Now => "now" }, self.soon.map(|a| a.elapsed()), past.answered, past.ended.map(|a| a.elapsed()), past.took)
    }
    pub fn passes(&mut self) {
        (self.haste, self.soon) = (Haste::None, None);
    }
}

#[cfg(test)]
fn past(at: Instant, took: u64) -> Past {
    Past {
        answered: true,
        ended: Some(at),
        took: Duration::from_millis(took),
    }
}

#[test]
fn a_pass_gives_three_times_its_time_back_at_least_400_ms_and_at_most_5_s() {
    let at = Instant::now();
    let pace = Pace::default();
    let lets = |took, ms| pace.lets(past(at, took), at + Duration::from_millis(ms));
    // 1,000 quick files give no more than 2.5 passes a second.
    assert!(lets(0, 399) && !lets(0, 400));
    assert!(lets(600, 1_799) && !lets(600, 1_800));
    assert!(lets(9_000, 4_999) && !lets(9_000, 5_000));
    // One that still runs is not cut, however long it takes.
    let runs = Past {
        answered: false,
        ..past(at, 1)
    };
    assert!(pace.lets(runs, at + Duration::from_secs(60)));
    // The first of all does not wait.
    let none = Past {
        answered: true,
        ..Past::default()
    };
    assert!(!pace.lets(none, at));
}

#[test]
fn an_edits_own_result_does_not_wait_and_one_of_very_many_waits_a_little() {
    let at = Instant::now();
    let after = |pace: &Pace, ms| pace.lets(past(at, 2_000), at + Duration::from_millis(ms));
    let mut pace = Pace::default();
    pace.result(Haste::None);
    assert!(after(&pace, 4_999));
    pace.soon = Some(at);
    assert!(after(&pace, 399) && !after(&pace, 400));
    // The pass that runs ends first, but not without end.
    let runs = Past {
        answered: false,
        ..past(at, 1)
    };
    assert!(pace.lets(runs, at + Duration::from_millis(4_999)));
    assert!(!pace.lets(runs, at + Duration::from_secs(5)));
    pace.result(Haste::Now);
    // A later one of many does not take its haste away.
    pace.result(Haste::Soon);
    assert!(!after(&pace, 0) && !pace.lets(runs, at));
    pace.passes();
    assert!(after(&pace, 4_999));
}

#[test]
fn the_first_of_many_that_wait_a_little_sets_the_time() {
    let mut pace = Pace::default();
    pace.result(Haste::Soon);
    let first = pace.soon.unwrap();
    std::thread::sleep(Duration::from_millis(2));
    pace.result(Haste::Soon);
    pace.records([1, 0]);
    assert_eq!((pace.soon, pace.haste), (Some(first), Haste::Soon));
    pace.passes();
    // Only a new one counts.
    pace.records([1, 0]);
    assert_eq!((pace.soon, pace.haste), (None, Haste::None));
    pace.records([1, 1]);
    assert_eq!(pace.haste, Haste::Now);
}
