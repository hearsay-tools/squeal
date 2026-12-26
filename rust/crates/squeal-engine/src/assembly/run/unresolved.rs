//! Which files the pending run leaves without a result, and why (032-737).
//! Nothing else keeps the reason of a file that never had a result.
use super::*;
use squeal_json::JsString;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unresolved {
    pub file: TestFileRef,
    /// The key it was selected at.
    pub key: String,
    pub reason: JsString,
    /// It ended, but its result could not be kept.
    pub ran: bool,
    pub timed_out: bool,
}

impl Flight {
    pub(in crate::assembly) fn end(&self, end: End) -> Finish {
        match end {
            End::NotStarted if self.not_started => Finish::NotStarted,
            End::Completed => Finish::Completed,
            End::TimedOut => Finish::TimedOut,
            End::Cancelled if self.returned() => Finish::Returned,
            End::Cancelled => Finish::Cancelled,
            _ => Finish::Lost,
        }
    }
}

impl WorktreeEngine {
    /// What the scheduler hears of a file. `None` is no word of it.
    pub(in crate::assembly) fn heard(&self, id: FileId, decision: Decision) -> Option<Report> {
        match decision {
            _ if self.inventory.incomplete(id).is_some() => Some(Report::Unknown),
            Decision::Accepted => Some(Report::Accepted),
            Decision::Unstable | Decision::Stale => Some(Report::Unstable),
            Decision::Cancelled | Decision::TimedOut => None,
            _ => Some(Report::Unknown),
        }
    }

    /// Not the files that run again by themselves, nor one that rests: its
    /// state says why.
    pub fn pending_unresolved(&self) -> Vec<Unresolved> {
        let (Some(batch), Some(f)) = (self.outcomes.pending(), self.flights.first()) else {
            return vec![];
        };
        let end = f.end(batch.end);
        let unknown = |id, decision| {
            self.scheduler
                .leaves_unknown(f.tier.id, end, self.heard(id, decision))
        };
        batch
            .files
            .iter()
            .zip(&f.tier.files)
            .filter(|(file, id)| unknown(**id, file.decision))
            .map(|(file, &id)| {
                let timed_out = end == Finish::TimedOut && self.config.timeout.is_some();
                let incomplete = self.inventory.incomplete(id);
                let (reason, ran) = match (&batch.failure, incomplete) {
                    (Some(failure), _) => (failure.clone(), false),
                    (_, Some(why)) => (
                        not_saved(why, self.inventory.gap(id).is_some()).into(),
                        batch.end == End::Completed,
                    ),
                    _ => plain(batch.end, file.decision),
                };
                Unresolved {
                    file: file.file.clone(),
                    key: file.key.clone(),
                    reason,
                    ran,
                    timed_out,
                }
            })
            .collect()
    }
}

fn not_saved(why: &str, open: bool) -> String {
    let unknown = if open {
        ", as not all of its imports are known"
    } else {
        ""
    };
    format!("no result of it is saved{unknown}: {why}")
}

/// The run gave no words of its own.
fn plain(end: End, decision: Decision) -> (JsString, bool) {
    let (text, ran) = match (end, decision) {
        (_, Decision::Invalid) | (End::Invalid, _) => ("its run's report was not valid", true),
        (_, Decision::NameCollision) => ("two of its tests have the same stored name", true),
        (_, Decision::UnprovedRemote) => ("ran on another machine than its key is for", true),
        (_, Decision::Focused) => ("only some of its tests ran", true),
        (End::Completed, _) => ("its run ended without a result for it", false),
        (End::TimedOut, _) => ("run timed-out", false),
        (End::NotStarted, _) => ("its run did not start", false),
        (End::Lost, _) => ("its run was lost before it ended", false),
        _ => ("run crashed", false),
    };
    (text.into(), ran)
}
