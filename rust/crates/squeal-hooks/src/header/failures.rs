use super::{
    J, Value,
    daemon::capitalize,
    registration::{Form, Registration, Scope},
};
use squeal_text::{
    check::{CheckId, format_check},
    decode::{Decoded, Fields, number, only_true, text, texts},
    detail::checks::Validity,
    js,
    js::num,
    retry::*,
    retry_views::RecordedFacts,
    words::{cap, list_paths, shell_word},
    work::{
        focused_views::{SourceLocation, TestFileFrame},
        test_frame::at_text,
    },
};

pub struct Failure {
    pub check: CheckId,
    pub validity: Validity,
    pub observed_at: f64,
    pub summary: J,
    pub location: Option<SourceLocation>,
    pub frame: Option<TestFileFrame>,
    pub recorded: Option<RecordedFacts>,
    pub recorded_unknown: bool,
    /// Seen in a run of a file that keeps no result (032-875).
    pub unsaved: bool,
    pub changes: Option<Vec<J>>,
}

impl Form {
    // TS preview and Stop status are not admission. A paid report may omit
    // a whole block with disclosure, never split a name or its why argument.
    fn field(self, value: J, limit: f64) -> J {
        match self {
            Form::Status | Form::Preview => cap(&value, limit),
            Form::Full | Form::Compact | Form::Brief => value,
        }
    }
}

impl Failure {
    pub fn decode(v: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(v, what)?;
        Ok(Self {
            check: f.req("check", CheckId::decode)?,
            validity: f.req("validity", Validity::decode)?,
            observed_at: f.req("observedAt", number)?,
            summary: f.req("summary", text)?,
            location: f.nullable("location", SourceLocation::decode)?,
            frame: f.opt("testFileFrame", TestFileFrame::decode)?,
            recorded: f.opt("recorded", RecordedFacts::decode)?,
            recorded_unknown: f.opt("recordedUnknown", only_true)?.is_some(),
            unsaved: f.opt("unsaved", only_true)?.is_some(),
            changes: f.opt("changesInClosure", texts)?,
        })
    }

    pub(super) fn name(&self, form: Form) -> J {
        form.field(format_check(&self.check), 300.)
    }
    fn path(&self) -> &J {
        match &self.check {
            CheckId::Test { test_path, .. }
            | CheckId::File { test_path, .. }
            | CheckId::Setup { test_path, .. } => test_path,
        }
    }

    pub(super) fn block(
        &self,
        r: &Registration<'_>,
        c: &J,
        advised: bool,
        shared: Option<&[J]>,
        scope: Scope,
        form: Form,
    ) -> J {
        let (here, now) = (r.worktree, r.now);
        let mut lines = vec![js!["FAIL  ", self.name(form)]];
        if !self.summary.is_empty() {
            lines.push(form.field(self.summary.clone(), 300.))
        }
        if let Some(loc) = &self.location {
            lines.push(at_text(loc, self.frame.as_ref()))
        }
        let matched = self.validity == Validity::Current && scope == Scope::Recorded;
        if self.unsaved {
            lines.push(unsaved_text(self.observed_at).into());
        } else if self.validity != Validity::Current {
            let validity = match self.validity {
                Validity::Pending => "pending",
                Validity::Stale => "stale",
                _ => "unknown",
            };
            lines.push(js![
                validity,
                ", observed at revision ",
                num(self.observed_at)
            ]);
        }
        // Keep the observation and its producer together. The producer's revision
        // can differ (inherited results) or be unknown even for a recorded match.
        let mut origin = J::new();
        if matched {
            origin.push_js(&js!["observed at revision ", num(self.observed_at)]);
            if self.recorded.is_some() || self.recorded_unknown {
                origin.push_str(". ");
            }
        }
        if let Some(f) = &self.recorded {
            let text = if advised {
                let fresh = if f.no_earlier_pass == Some(true) {
                    format!("; {NO_EARLIER_PASS_TEXT} it")
                } else {
                    String::new()
                };
                js![
                    recorded_where_text(f, here, now),
                    fresh,
                    "; ",
                    retry_state_text(f)
                ]
            } else {
                recorded_text(
                    f,
                    here,
                    now,
                    &RetryCommandWords {
                        command: c.clone(),
                        path: self.path().clone(),
                    },
                )
            };
            origin.push_js(&capitalize(&text));
        } else if self.recorded_unknown {
            origin.push_js(&capitalize(&RECORDED_UNKNOWN_TEXT.into()))
        }
        if !origin.is_empty() {
            lines.push(origin)
        }
        if let Some(paths) = &self.changes
            && Some(paths.as_slice()) != shared
        {
            lines.push(if paths.is_empty() {
                js!["none of the ", CHANGED, " are in its imports"]
            } else {
                js!["its imports include ", CHANGED, ": ", list_paths(paths, 3.)]
            })
        }
        js::join(&lines, "\n      ")
    }
}

const CHANGED: &str = "files changed here since this session started";

/// Pick the most frequent list, breaking ties in original block order.
pub(super) fn shared(fs: &[Failure], more: usize, form: Form) -> (Option<&[J]>, Option<J>) {
    let mut counts = std::collections::HashMap::new();
    for paths in fs.iter().filter_map(|f| f.changes.as_deref()) {
        *counts.entry(paths).or_insert(0) += 1usize;
    }
    let mut best = None;
    let mut n = 1;
    for paths in fs.iter().filter_map(|f| f.changes.as_deref()) {
        if counts[paths] > n {
            best = Some(paths);
            n = counts[paths];
        }
    }
    let line = best.map(|paths| {
        // The files behind a failure that is only counted are not known here.
        if more > 0 {
            let which = format!("{n} of the first {} failing tests", fs.len());
            return if paths.is_empty() {
                js!["None of the ", CHANGED, " are imported by ", which]
            } else {
                js![which, " import ", CHANGED, ": ", list_paths(paths, 3.)]
            };
        }
        let which = if n == fs.len() {
            format!("the {n} failing tests")
        } else {
            format!("{n} of the {} failing tests", fs.len())
        };
        if paths.is_empty() {
            return js!["None of the ", CHANGED, " are imported by ", which];
        }
        let subject = if n == fs.len() {
            format!("All {n} failing tests")
        } else {
            which
        };
        js![subject, " import ", CHANGED, ": ", list_paths(paths, 3.)]
    });
    (best, line.map(|l| form.field(l, 1000.)))
}

pub(super) fn advice(fs: &[Failure], command: &J) -> Option<J> {
    let mut parts = vec![];
    if fs
        .iter()
        .filter_map(|f| f.recorded.as_ref())
        .any(|f| f.no_earlier_pass == Some(true))
    {
        parts.push(js![
            "Where ",
            NO_EARLIER_PASS_TEXT,
            " a failure, look first at the changed files it reads"
        ]);
    }
    let mut files = vec![];
    let mut fresh = true;
    let mut seen = std::collections::HashSet::new();
    for failure in fs {
        if let Some(f) = &failure.recorded
            && f.retry.is_none()
            && busy_load(f.load_per_cpu)
        {
            if seen.insert(failure.path()) {
                files.push(shell_word(failure.path()))
            }
            fresh &= f.no_earlier_pass == Some(true);
        }
    }
    if !files.is_empty() {
        let words = js::join(&files, " ");
        let named = if files.len() > 5 || words.len_utf16() > 400 {
            "<test file>...".into()
        } else {
            words
        };
        let when = if fresh {
            "if the changed files are not the cause, "
        } else {
            ""
        };
        parts.push(js![
            when,
            "`",
            command,
            " retry ",
            named,
            " --reason load` runs ",
            if files.len() == 1 { "it" } else { "them" },
            " once more when the one-minute load average is below the CPU count"
        ]);
    }
    (!parts.is_empty()).then(|| capitalize(&js::join(&parts, "; ")))
}
