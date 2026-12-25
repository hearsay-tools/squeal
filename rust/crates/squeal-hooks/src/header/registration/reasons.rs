//! Bounded Stop policy reasons shared by the daemon and the header vectors.
use super::{Failure, Header, J, More, RenderError, prove};
use crate::{news::Validity, stop::Reason};
use squeal_text::{check::format_check, js, js::num, words::plural};

/// The Stop reason lists ten, independently of the news and status limits.
#[derive(Default)]
pub struct StopNames {
    shown: Vec<J>,
    n: usize,
}

impl StopNames {
    pub fn add(&mut self, name: impl FnOnce() -> J) {
        self.add_up_to(10, name);
    }
    pub fn add_up_to(&mut self, limit: usize, name: impl FnOnce() -> J) {
        if self.n < limit {
            self.shown.push(name());
        }
        self.n += 1;
    }
    pub fn empty(&self) -> bool {
        self.n == 0
    }
    pub fn verb<'a>(&self, one: &'a str, many: &'a str) -> &'a str {
        if self.n == 1 { one } else { many }
    }
    pub fn count(&self, noun: &str) -> String {
        plural(self.n as f64, noun)
    }
    pub fn listed(&self) -> J {
        let mut text = js::join(&self.shown, ", ");
        let more = self.n - self.shown.len();
        if more > 0 {
            text.push_str(&format!(" and {more} more"));
        }
        text
    }
}

pub fn known_failures_reason(h: &Header, failures: &[Failure]) -> Result<J, RenderError> {
    prove(h, failures, More::default())?;
    let revision = h.revision();
    let mut current = StopNames::default();
    let mut pending = StopNames::default();
    let mut unrun = StopNames::default();
    for f in failures {
        let earlier = || {
            js![
                format_check(&f.check),
                " (failed at revision ",
                num(f.observed_at),
                ")"
            ]
        };
        match f.validity {
            Validity::Current => current.add(|| format_check(&f.check)),
            Validity::Pending => pending.add(earlier),
            Validity::Unknown | Validity::Stale => unrun.add(earlier),
        }
    }
    if current.empty() {
        return Err(RenderError::Incomplete);
    }
    let mut text = js![
        "Squeal policy stop.blockOnKnownFailures is on and ",
        current.count("known failure"),
        current.verb(" exists", " exist"),
        format!(" at revision {revision}: "),
        current.listed(),
        "."
    ];
    if !pending.empty() {
        text.push_js(&js![
            " ",
            pending.count("check"),
            " last failed at an earlier revision and ",
            pending.verb("its re-run", "their re-runs"),
            format!(" at revision {revision} "),
            pending.verb("is", "are"),
            " pending: ",
            pending.listed(),
            "."
        ]);
    }
    if !unrun.empty() {
        text.push_js(&js![
            " ",
            unrun.count("check"),
            " last failed at an earlier revision and ",
            unrun.verb("has", "have"),
            " no result for the current files: ",
            unrun.listed(),
            "."
        ]);
    }
    Ok(text)
}

/// Only recorded status qualifies a checkpoint with the installation caveat.
pub fn full_suite_reason(h: &Header, command: &J, recorded: bool) -> J {
    let revision = h.revision();
    let previous = h.last_suite.map_or_else(
        || "none completed at any revision".into(),
        |r| format!("the last one completed at revision {}", js::num(r)),
    );
    let missing = if recorded && h.awaiting {
        format!(
            "a full-suite checkpoint cannot count at revision {revision} while awaiting dependency installation"
        )
        .into()
    } else if let Some(failed) = &h.failed {
        js![
            "a full-suite checkpoint cannot count at revision ",
            revision,
            ": ",
            failed
        ]
    } else {
        format!("no full-suite checkpoint completed at revision {revision}").into()
    };
    js![
        "Squeal policy stop.requireFullSuite is on and ",
        missing,
        format!("; {previous}. `"),
        Reason::FullSuite
            .command(command)
            .expect("full suite has a command"),
        "` starts one."
    ]
}
