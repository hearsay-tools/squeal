//! Reporting inputs, never a current-status projection. The observation revision
//! belongs to the individual check, not necessarily the Stop revision.
use super::*;
use news::{CheckId, Outcome};

#[derive(Default)]
pub struct Recorded {
    /// Header check counts exclude setup. File checks are a subset.
    pub checks: Counts,
    pub file_checks: Counts,
    /// Listed files by header class. A queued retry can be pending here
    /// while closed for required policy (all recorded checks match).
    pub files: Counts,
    pub failures: Vec<RecordedFailure>,
}

#[derive(Default, Debug, PartialEq)]
pub struct Counts {
    pub matched: usize,
    pub pending: usize,
    pub stale: usize,
    pub unknown: usize,
}

pub struct RecordedFailure {
    pub state_index: usize,
    pub check: CheckId,
    pub observed_at: Option<i64>,
    pub class: RecordedClass,
}

impl Counts {
    pub(super) fn add(&mut self, class: RecordedClass) {
        match class {
            RecordedClass::Matched => self.matched += 1,
            RecordedClass::Pending => self.pending += 1,
            RecordedClass::Stale => self.stale += 1,
            RecordedClass::Unknown => self.unknown += 1,
        }
    }
}

impl Recorded {
    pub(super) fn check(&mut self, state_index: usize, s: &news::State, class: RecordedClass) {
        if !matches!(s.check, CheckId::Setup { .. }) {
            self.checks.add(class);
        }
        if matches!(s.check, CheckId::File { .. }) {
            self.file_checks.add(class);
        }
        if s.seen.outcome == Outcome::Fail {
            self.failures.push(RecordedFailure {
                state_index,
                check: s.check.clone(),
                observed_at: s.observed_at,
                class,
            });
        }
    }
}

// TS toKnownFailure defaults the failure (not the consumer view) to "".
pub(super) fn untold(
    roots: &news::TempRoots,
    failure: Option<&J>,
    prior_fail: Option<Option<&J>>,
) -> bool {
    stop::untold(roots, Some(failure.unwrap_or(&J::new())), prior_fail)
}

#[test]
fn only_the_recorded_failure_defaults_a_missing_fingerprint_to_empty() {
    let roots = news::TempRoots::new(&["/tmp"]);
    assert!(untold(&roots, None, Some(None)));
    assert!(!untold(&roots, None, Some(Some(&J::new()))));
}
