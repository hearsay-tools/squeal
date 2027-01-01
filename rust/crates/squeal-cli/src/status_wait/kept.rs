//! 032-1207: the last cut that a named wait proved in sync, kept while it goes
//! on. If the last look before the deadline proves nothing, the wait answers
//! with this one, whole, and says when it was proved. It never carries a
//! verdict. A later look that knows more, though it proved nothing, drops it:
//! then the wait says `unsynced` beside what that look read.
use super::*;
use decision::{Decision, Verdict};
use std::collections::HashMap;

pub(super) struct Kept {
    answer: Answer,
    /// How many checks the daemon counted as failed at the proof.
    failed: i64,
}

impl Kept {
    /// `None` for a cut that has a verdict or could not say why it has none.
    pub fn of(
        status: Value,
        selected: Selection,
        proof: Option<&Value>,
        start: Instant,
        at: Instant,
    ) -> Option<Self> {
        let answer = Answer {
            status,
            synced: !selected.readers_pending,
            selected,
            outcome: "timeout",
            start,
            edit: None,
            taking: false,
            asked: vec![],
            alone: false,
            as_of: Some(at.duration_since(start)),
        };
        let open = matches!(Decision::classify(&answer).verdict, Verdict::None(why) if why != look::REASON);
        open.then(|| Self {
            answer,
            failed: proof.map_or(0, |p| n(&p["failed"])),
        })
    }

    /// The cut and how long into the wait it was proved.
    pub fn cut(&self) -> (&Selection, Duration) {
        (&self.answer.selected, self.answer.as_of.unwrap_or_default())
    }

    /// Whether a later look, which proved nothing, knows nothing against it:
    /// no edit, hold, problem or missing daemon, no failure or test file that
    /// this cut does not have, no result withdrawn, no run that ended without
    /// one, no list that is open again. A result that landed is no reason.
    /// `cuts`: what the daemon answered to that look. `queue`: it told its
    /// whole queue, so a file that is in none of its phases waits no more.
    pub fn stands(
        &self,
        status: &Value,
        selected: &Selection,
        cuts: &[Option<&Value>],
        queue: bool,
    ) -> bool {
        let (had, cut) = (&self.answer.status, &self.answer.selected);
        let news = |c: &Value| {
            c["revision"] != had["revision"]
                || n(&c["failed"]) > self.failed
                || ["quiet", "conflict", "held", "problem", "unsatisfiable"]
                    .iter()
                    .any(|k| yes(&c[*k]))
        };
        let failures = list(&had["knownFailures"]);
        let known = |f: &Value| {
            failures
                .iter()
                .any(|old| old["check"] == f["check"] && old["validity"] == f["validity"])
        };
        let files: HashMap<_, _> = (cut.files.iter()).map(|f| (&f.row.test_file, f)).collect();
        // What a look finds of a file, beside what this cut says of it.
        let agrees = |now: &selection::File| {
            files
                .get(&now.row.test_file)
                .is_some_and(|f| match (f.state, now.state) {
                    (Validity::Current, Validity::Current) => {
                        now.row.key == f.row.key && now.verdict == f.verdict
                    }
                    (Validity::Current, _) => false,
                    (Validity::Pending, Validity::Stale | Validity::Unknown) => !queue,
                    _ => true,
                })
        };
        // Without its readers a look can find fewer files, never others.
        let selects = selected.readers_pending
            || (selected.files.len() == cut.files.len()
                && selected.unmatched == cut.unmatched
                && selected.not_run == cut.not_run);
        let opened = |k: &str| yes(&status[k]) && !yes(&had[k]);
        status["revision"] == had["revision"]
            && status["daemon"]["state"] == "alive"
            && list(&status["holds"]).is_empty()
            && selected.holds == cut.holds
            && selected.unseen.is_empty()
            && selected.failed == cut.failed
            && !opened("runnerPartPending")
            && !opened("awaitingInstall")
            && (yes(&status["testFilesListed"]) || !yes(&had["testFilesListed"]))
            && !cuts.iter().flatten().any(|c| !c.is_null() && news(c))
            && list(&status["knownFailures"]).iter().all(known)
            && selects
            && selected.files.iter().all(agrees)
    }

    pub fn answer(self, asked: Vec<ask::Ask>) -> Answer {
        Answer {
            asked,
            ..self.answer
        }
    }
}

#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;
