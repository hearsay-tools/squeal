//! Which files the pending run leaves without a result, and why (032-737).
//! Nothing else keeps the reason of a file that never had a result.
use super::*;
use crate::outcomes::FileOutcome;
use squeal_json::JsString;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unresolved {
    pub file: TestFileRef,
    /// The key it was selected at. None if no key of it is saved.
    pub key: Option<String>,
    pub reason: JsString,
    /// It ended, but its result could not be kept.
    pub ran: bool,
    pub samples: Vec<String>,
    pub timed_out: bool,
}

impl Flight {
    pub(in crate::assembly) fn end(&self, batch: &ResultBatch) -> Finish {
        match batch.end {
            // Only projects interrupted by a sibling setup have no report.
            // Its own files report Unknown and stay put.
            End::NotStarted if !batch.setups.failed.is_empty() => Finish::Cancelled,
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
    fn saves(&self, id: FileId) -> Option<Saving<'_>> {
        (self.inventory).saves(&self.ledger, id, self.tentative_inventory())
    }

    /// What the scheduler hears of a file. `None` is no word of it.
    pub(in crate::assembly) fn heard(&self, id: FileId, file: &FileOutcome) -> Option<Report> {
        match file.decision {
            _ if self.saves(id).and_then(Saving::refusal).is_some() => Some(Report::Unknown),
            Decision::Accepted => Some(Report::Accepted),
            Decision::Seen if file.unsaved.is_some() => {
                Some(file.cause.map_or(Report::Unstable, Report::Refused))
            }
            Decision::Unstable | Decision::Stale => {
                Some(file.cause.map_or(Report::Unstable, Report::Refused))
            }
            Decision::Cancelled | Decision::TimedOut => None,
            _ => Some(Report::Unknown),
        }
    }

    fn has_key(&self, file: &TestFileRef) -> bool {
        let index = self.inventory.index.as_ref();
        let key = index.and_then(|i| i.get(&self.ledger, file));
        key.is_some_and(|key| self.keyed(file, key))
    }

    /// The pending run's results of another machine for files that make an
    /// input, which is not here. The store had no key for them, and it gets
    /// the key with the result: each row at this revision.
    pub fn pending_keys(&self) -> (i64, Vec<TestFileRef>) {
        let revision = self.ledger.number();
        let index = self.inventory.index.as_ref();
        let (Some(batch), Some(index)) = (self.outcomes.pending(), index) else {
            return (revision, vec![]);
        };
        // Else the rows have no key because a new list is due, which gives it.
        if !index.fresh(&self.ledger) {
            return (revision, vec![]);
        }
        let accepted = batch.files.iter().filter(|f| {
            let id = self.inventory.id(&self.ledger, &f.file);
            f.decision == Decision::Accepted
                && f.remote.is_some()
                && id.is_some_and(|id| self.saves(id) == Some(Saving::Elsewhere))
                && index
                    .get(&self.ledger, &f.file)
                    .is_some_and(|k| k.key == f.key)
        });
        (revision, accepted.map(|f| f.file.clone()).collect())
    }

    /// Not the files that run again by themselves, nor one that rests: its
    /// state says why.
    pub fn pending_unresolved(&self) -> Vec<Unresolved> {
        let (Some(batch), Some(f)) = (self.outcomes.pending(), self.flights.first()) else {
            return vec![];
        };
        let end = f.end(batch);
        let unknown = |id, file| {
            self.scheduler
                .leaves_unknown(f.tier.id, end, self.heard(id, file))
        };
        batch
            .files
            .iter()
            .zip(&f.tier.files)
            .filter(|(file, id)| file.unsaved.is_some() || unknown(**id, file))
            .map(|(file, &id)| {
                if let Some((key, reason)) = &file.unsaved {
                    return Unresolved {
                        file: file.file.clone(),
                        key: Some(key.clone()),
                        reason: reason.clone(),
                        ran: true,
                        timed_out: false,
                        samples: vec![],
                    };
                }
                let timed_out = end == Finish::TimedOut && self.config.timeout.is_some();
                let refusal = self.saves(id).and_then(Saving::refusal);
                let mut samples = vec![];
                let summary = file.states.iter().find_map(|s| s.summary.as_ref());
                let (reason, ran) = match (&batch.failure, refusal, summary) {
                    (Some(failure), _, _) => (failure.clone(), batch.end == End::Completed),
                    (_, Some(why), _) => (why.into(), batch.end == End::Completed),
                    (_, _, Some(why))
                        if file.decision == Decision::Unknown && batch.end == End::Completed =>
                    {
                        samples.clone_from(&file.unmade);
                        (why.clone(), true)
                    }
                    _ => plain(batch.end, file.decision),
                };
                Unresolved {
                    file: file.file.clone(),
                    key: self.has_key(&file.file).then(|| file.key.clone()),
                    reason,
                    ran,
                    timed_out,
                    samples,
                }
            })
            .collect()
    }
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
