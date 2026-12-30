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
            asked: vec![],
            as_of: Some(at.duration_since(start)),
        };
        let open = matches!(Decision::classify(&answer).verdict, Verdict::None(why) if why != look::REASON);
        open.then(|| Self {
            answer,
            failed: proof.map_or(0, |p| n(&p["failed"])),
        })
    }

    /// Whether a later look, which proved nothing, knows nothing against it:
    /// no edit, hold, problem or missing daemon, no failure that this cut does
    /// not have, and no result withdrawn. A result that landed is no reason.
    /// `cuts`: what the daemon answered to that look.
    pub fn stands(&self, status: &Value, selected: &Selection, cuts: &[Option<&Value>]) -> bool {
        let cut = &self.answer;
        let revision = &cut.status["revision"];
        let news = |c: &Value| {
            c["revision"] != *revision
                || n(&c["failed"]) > self.failed
                || ["quiet", "conflict", "held", "problem", "unsatisfiable"]
                    .iter()
                    .any(|k| yes(&c[*k]))
        };
        let had = list(&cut.status["knownFailures"]);
        let known = |f: &Value| {
            had.iter()
                .any(|old| old["check"] == f["check"] && old["validity"] == f["validity"])
        };
        let files: HashMap<_, _> = (selected.files.iter())
            .map(|f| (&f.row.test_file, f))
            .collect();
        let withdrawn = |f: &selection::File| {
            f.state == Validity::Current
                && files.get(&f.row.test_file).is_some_and(|now| {
                    now.state != Validity::Current
                        || now.row.key != f.row.key
                        || now.verdict != f.verdict
                })
        };
        status["revision"] == *revision
            && status["daemon"]["state"] == "alive"
            && list(&status["holds"]).is_empty()
            && selected.failed == cut.selected.failed
            && !cuts.iter().flatten().any(|c| !c.is_null() && news(c))
            && list(&status["knownFailures"]).iter().all(known)
            && !cut.selected.files.iter().any(withdrawn)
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
