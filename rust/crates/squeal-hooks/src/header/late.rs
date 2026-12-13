use super::{BoundFile, Header, J, LateKind, Own, Timings, Value, daemon::capitalize};
use squeal_json::object;
use squeal_text::{
    js,
    words::{duration_text_by, shell_word},
    work::feed_late::{late_of, read_wait_text, runners_have},
    zone::utc_time_text,
};

const FEED_LATE_MS: f64 = 60_000.;

pub struct OwedFile<'a> {
    pub path: &'a J,
    pub from: i64,
    pub created_at: Option<f64>,
    pub timing: BoundFile<'a>,
    /// A live tier past its overrun time, with this file not yet ended.
    pub overrunning: bool,
}

pub struct Edits<'a> {
    pub since: i64,
    pub refined: bool,
    pub files: usize,
    pub unknown: usize,
    pub owed: &'a [OwedFile<'a>],
    pub revision_created_at: Option<f64>,
    pub timing: Timings<'a>,
}
impl Edits<'_> {
    pub fn count(&self, spans: bool) -> Option<Own> {
        (self.refined && self.files > 0).then_some(Own {
            files: self.files,
            unknown: self.unknown,
            owed: self.owed.len(),
            since: spans.then_some(self.since),
        })
    }
    fn owed_line(&self, c: &J, age: f64, from: i64) -> J {
        let count = self.count(false).expect("an owed file is counted");
        let mut line = js![
            capitalize(&count.count().into()),
            ", ",
            duration_text_by(age, f64::floor),
            format!(
                " after your edit at revision {from}. Passes stay silent unless they follow a failure; Squeal says once when it has caught up. "
            )
        ];
        if let Some(f) = self.owed.iter().find(|f| f.overrunning) {
            line.push_js(&js![
                f.path,
                " has run far past its usual time and may be hung; `",
                c,
                " why ",
                shell_word(f.path),
                "` shows its run. "
            ]);
        }
        if self.owed.len() > 3 {
            return js![
                line,
                "To have them now, `",
                c,
                " status --wait 60000 <path>...` runs the files your paths select first."
            ];
        }
        let paths: Vec<_> = self.owed.iter().map(|f| shell_word(f.path)).collect();
        let them = if paths.len() == 1 { "it" } else { "them" };
        js![
            line,
            "To have ",
            them,
            " now, `",
            c,
            " status --wait 60000 ",
            js::join(&paths, " "),
            "` runs ",
            them,
            " first."
        ]
    }
    fn caught(&self, revision: &str) -> J {
        let files = self.files;
        let unknown = self.unknown;
        let which = if files == 1 {
            format!("The 1 test file your edits affect has run at revision {revision}")
        } else {
            format!("All {files} test files your edits affect have run at revision {revision}")
        };
        if unknown == 0 {
            js![which, ", with no new failure."]
        } else {
            js![
                which,
                format!(
                    ": {} with results, {unknown} with no result (unknown); no new failure.",
                    files - unknown
                )
            ]
        }
    }
}

#[derive(Default)]
pub struct LateNotes {
    pub late: Option<LateKind>,
    pub caught_up: bool,
    pub line: Option<J>,
    /// None keeps the slot. Some(null) clears it. A silent clear needs no delivery.
    pub mark: Option<Value>,
}

#[derive(Clone, Copy)]
pub enum Delivery {
    Tool,
    /// Includes Stop and peeks. `shown_all` requires a displayed, counted, complete own count.
    Other {
        shown_all: bool,
    },
    /// A delivered new failure ends an open late state on every path, even registration.
    Failed,
}

impl Header {
    fn first_late(&self, e: &Edits, at: f64, after: i64, c: &J) -> Option<(LateKind, J)> {
        if self.tiers.revision <= after as f64 || !self.may_say_late() {
            return None;
        }
        if let Some(since) = late_of(self.daemon.as_ref()) {
            return Some((
                LateKind::Unread,
                js![
                    "Squeal has not read edits made after ",
                    utc_time_text(since),
                    ", so it has not queued their test files. ",
                    read_wait_text(c)
                ],
            ));
        }
        if !e.refined {
            let age = at - e.revision_created_at?;
            if age <= FEED_LATE_MS || age <= e.timing.bound_ms(&[]) {
                return None;
            }
            let line = js![
                runners_have(self.runners.as_deref(), true),
                " not yet listed the test files of revision ",
                self.revision(),
                ", so Squeal has not queued them. `",
                c,
                " status --wait 60000 <path>...` waits until they are listed, then for the files your paths select."
            ];
            return Some((LateKind::Unlisted, line));
        }
        let due = e.owed.iter().filter(|o| o.from > after);
        let oldest = due.clone().min_by_key(|o| o.from)?;
        let age = at - oldest.created_at?;
        let bound = e
            .timing
            .bound_ms(&due.map(|o| o.timing).collect::<Vec<_>>());
        let bound = if bound == 0. { FEED_LATE_MS } else { bound };
        (age > bound).then(|| (LateKind::Owed, e.owed_line(c, age, oldest.from)))
    }

    /// `prior` is the editsLate slot. The header must name the latest revision.
    pub fn late_notes(
        &self,
        prior: &Value,
        delivery: Delivery,
        e: &Edits,
        at: f64,
        c: &J,
    ) -> LateNotes {
        let mut notes = LateNotes::default();
        let open = prior.as_i64().is_some();
        if matches!(delivery, Delivery::Failed) {
            notes.mark = open.then(|| object! {"ended"=>self.tiers.revision as i64});
            return notes;
        }
        if !self.fresh || e.unknown > e.files || e.owed.len() > e.files {
            return notes;
        }
        if open {
            if !e.refined || !e.owed.is_empty() || late_of(self.daemon.as_ref()).is_some() {
                return notes;
            }
            match delivery {
                Delivery::Tool => {
                    notes.mark = Some(Value::Null);
                    if e.files > 0 {
                        notes.caught_up = true;
                        notes.line = Some(e.caught(&self.revision()))
                    }
                }
                Delivery::Other { shown_all: true } if e.files > 0 => {
                    notes.mark = Some(Value::Null)
                }
                _ => (),
            }
        } else if matches!(delivery, Delivery::Tool) {
            let after = e.since.max(prior["ended"].as_i64().unwrap_or_default());
            if let Some((kind, line)) = self.first_late(e, at, after, c) {
                notes.late = Some(kind);
                notes.line = Some(line);
                notes.mark = Some(Value::from(self.tiers.revision as i64));
            }
        }
        notes
    }
}
