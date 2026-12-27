//! 032-1034. While a whole project runs, each result would have the scores of all
//! files judged again. As in stable (`coverage/pace.ts`), a pass gives time back:
//! the results and records that come during it and in the time after it share the
//! next one. An edit and its result, a question and the end of the runs do not wait.
use super::*;
use std::time::Instant;

/// So many times what the last pass took, as the runs wait for each other
/// (`assembly/gather.rs`), and never longer than this.
const ROUNDS: u32 = 3;
const LONGEST: Duration = Duration::from_secs(5);

/// What the worker says of its last pass.
#[derive(Clone, Copy, Default)]
pub(super) struct Past {
    /// The pass it was given last has answered.
    pub answered: bool,
    pub ended: Option<Instant>,
    pub took: Duration,
}
impl Past {
    pub fn rests(&self, now: Instant) -> bool {
        let rest = (self.took * ROUNDS).min(LONGEST);
        !self.answered || (self.ended).is_some_and(|at| now.saturating_duration_since(at) < rest)
    }
}

#[derive(Default)]
pub(super) struct Pace {
    /// A result or a record that nobody lets wait came since the last pass.
    hurry: bool,
    /// Such records among those that the helper has saved.
    records: u64,
    /// Something new waits for the next pass.
    pub waits: bool,
}
impl Pace {
    /// `run`: the pending run is one that the engine does not let wait either.
    pub fn result(&mut self, run: bool) {
        self.hurry |= run;
    }
    pub fn records(&mut self, saved: u64) {
        self.hurry |= std::mem::replace(&mut self.records, saved) != saved;
    }
    pub fn pauses(&self, e: &WorktreeEngine, past: Past) -> bool {
        !self.hurry && !e.asked() && e.goes_on() && past.rests(Instant::now())
    }
    pub fn passes(&mut self) {
        self.hurry = false;
    }
}

#[test]
fn a_pass_gives_three_times_its_time_back_and_at_most_five_seconds() {
    let at = Instant::now();
    let past = |took: u64| Past {
        answered: true,
        ended: Some(at),
        took: Duration::from_millis(took),
    };
    let rests = |past: Past, ms: u64| past.rests(at + Duration::from_millis(ms));
    assert!(rests(past(100), 299) && !rests(past(100), 300));
    assert!(rests(past(9_000), 4_999) && !rests(past(9_000), 5_000));
    // One that still runs is not cut, however long it takes.
    let runs = Past {
        answered: false,
        ..past(1)
    };
    assert!(rests(runs, 60_000));
    assert!(!rests(past(0), 0));
}

#[test]
fn a_result_or_a_record_that_hurries_ends_the_pause_for_one_pass() {
    let mut pace = Pace::default();
    let mut after = |act: fn(&mut Pace)| {
        act(&mut pace);
        let hurries = pace.hurry;
        pace.passes();
        hurries
    };
    assert!(!after(|p| p.result(false)));
    assert!(after(|p| p.result(true)));
    // A later one of many does not take its haste away.
    assert!(after(|p| {
        p.result(true);
        p.result(false);
    }));
    assert!(after(|p| p.records(1)));
    assert!(!after(|p| p.records(1)));
}
