//! Lines that distinguish origin, registration evidence and currentness.
use super::{BeforeEdits, Entry, Kind, Origin, Outcome, Validity};

/// Of a test that keeps no result: what the run saw, and no more.
const NOT_SAVED: &str = ", not a saved result";
use squeal_json::JsString;
use squeal_text::{
    js,
    retry::retry_text,
    retry_views::{RetryFact, RetryOutcome},
    work::test_frame::at_text,
};

fn short(commit: &JsString) -> JsString {
    commit.slice(0, 12)
}
fn commit_text(commit: &Option<JsString>) -> JsString {
    match commit {
        Some(c) => js!["commit ", short(c)],
        None => "no commit".into(),
    }
}
fn worktree_at(wt: &JsString, root: &Option<JsString>, commit: &Option<JsString>) -> JsString {
    js![
        root.clone().unwrap_or_else(|| js!["worktree ", wt]),
        " at ",
        commit_text(commit)
    ]
}
fn before_text(before: Option<&BeforeEdits>) -> Option<JsString> {
    match before? {
        BeforeEdits::Passed => None,
        BeforeEdits::Failed {
            worktree,
            root,
            commit,
        } => Some(js![
            "it also failed before your edits (",
            worktree_at(worktree, root, commit),
            ")"
        ]),
        BeforeEdits::Missing { commit } => {
            let mut s = JsString::from(
                "Squeal has no earlier result for this test, so it cannot tell whether your edits caused it",
            );
            if let Some(c) = commit {
                s.push_js(&js![
                    "; to settle it, run it in a checkout of ",
                    short(c),
                    ": its result is shared with this worktree"
                ]);
            }
            Some(s)
        }
    }
}

impl Outcome {
    pub(super) fn upper(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Skip => "SKIP",
            Self::Unknown => "UNKNOWN",
        }
    }
}
impl Origin {
    fn name(&self) -> Option<JsString> {
        match self {
            Self::Own => None,
            Self::Inherited {
                worktree,
                root,
                commit,
            } => Some(worktree_at(worktree, root, commit)),
            Self::Imported { id, source, commit } => Some(
                source
                    .clone()
                    .unwrap_or_else(|| js!["import ", id, " at ", commit_text(commit)]),
            ),
        }
    }
}

impl Entry<'_> {
    pub(super) fn summary(&self) -> Option<&JsString> {
        self.state?.summary.as_ref()
    }
    pub(super) fn at(&self, frame: bool) -> Option<JsString> {
        Some(at_text(
            self.state?.evidence.location.as_ref()?,
            if frame { self.facts.frame } else { None },
        ))
    }
    pub(super) fn seen(&self, revision: i64) -> JsString {
        let origin = &self.state.unwrap().evidence.origin;
        let change = match self.kind {
            Kind::FailChanged => "FAIL -> FAIL, failure changed".to_string(),
            _ => match self.from {
                Some(o) => format!("{} -> FAIL", o.upper()),
                None if matches!(self.facts.before, Some(BeforeEdits::Passed)) => {
                    "PASS -> FAIL".into()
                }
                None => "first observed: FAIL".into(),
            },
        };
        let mut line = match before_text(self.facts.before) {
            Some(b) => js![change, "; ", b, "; "],
            None => js![change, ", "],
        };
        let by = if self.baseline {
            "by the baseline "
        } else {
            ""
        };
        line.push_js(&match (origin, origin.name()) {
            (Origin::Imported { .. }, Some(name)) => js!["imported from ", name, " ", by],
            (Origin::Inherited { .. }, Some(name)) => {
                js!["seen by Squeal's run in ", name, ", inherited ", by]
            }
            _ => js![
                "seen by Squeal's ",
                if self.baseline { "baseline " } else { "" },
                "run "
            ],
        });
        line.push_str(&format!("at revision {}", self.observed_at));
        match self.validity {
            Some(Validity::Pending) => line.push_str(&format!(", revision {revision} pending")),
            Some(Validity::Stale) => line.push_str(&match self.unsaved() {
                None => ", stale".into(),
                Some("") => NOT_SAVED.into(),
                Some(why) => format!("{NOT_SAVED}: {why}"),
            }),
            _ => (),
        }
        line
    }
    fn unsaved(&self) -> Option<&str> {
        self.state?.evidence.unsaved.as_deref()
    }
    pub(super) fn recovery(&self, revision: i64) -> Option<JsString> {
        let mut parts = vec![];
        let observed = self.observed_at;
        match self.validity {
            Some(Validity::Pending) => parts.push(
                format!("observed at revision {observed}, revision {revision} pending").into(),
            ),
            Some(Validity::Stale) if self.unsaved().is_some() => {
                parts.push(format!("seen at revision {observed}{NOT_SAVED}").into())
            }
            Some(Validity::Stale) => {
                parts.push(format!("stale, observed at revision {observed}").into())
            }
            _ => (),
        }
        let origin = &self.state?.evidence.origin;
        if let Some(name) = origin.name() {
            parts.push(js![
                if matches!(origin, Origin::Inherited { .. }) {
                    "inherited"
                } else {
                    "imported"
                },
                " from ",
                name
            ]);
        }
        (!parts.is_empty()).then(|| js::join(&parts, "; "))
    }
    pub(super) fn flaky(&self) -> Option<JsString> {
        let note = self.facts.flaky?;
        let flip = if note.recovered {
            "FAIL -> PASS"
        } else {
            "PASS -> FAIL"
        };
        let more = if note.no_earlier_pass {
            "; no pass at these inputs is on record before the FAIL, so the flakiness may be new with the changed files it reads"
        } else {
            ""
        };
        Some(js!["Flaky: ", flip, " under the same tracked inputs", more])
    }
    pub(super) fn notes(&self, lines: &mut Vec<JsString>, pointed: &mut bool) {
        if let Some(note) = self.flaky() {
            lines.push(note);
            if !*pointed {
                lines.push("A file a test reads that Squeal does not track can differ between the two runs; `inputs` in squeal.config.json declares such a file.".into());
                *pointed = true;
            }
        }
        if let Some(reason) = self.facts.retry {
            let mut text = retry_text(&RetryFact {
                reason,
                outcome: RetryOutcome::Passed,
            });
            text[..1].make_ascii_uppercase();
            lines.push(text.into());
        }
    }
}
