//! Pure text for the two Stop entries.
mod recorded;
mod required;
#[cfg(test)]
mod tests;
mod words;

use crate::{context::Status, delivery, stop_facts::Facts};
pub use recorded::{recorded_header, recorded_lines};
use rusqlite::{Error, Result};
use squeal_hooks::{
    header::Display,
    news::CheckId,
    stop::{self, Hold, Reason, Report},
};
use squeal_json::JsString as J;
use squeal_text::{check::format_check, js, words::plural};
use words::*;

/// The waiting entry's decision survives taking the turn and losing a later delivery.
pub struct Decided {
    revision: i64,
    reason: J,
    status: J,
}

impl Decided {
    /// Supply only admitted news. A failed or missed delivery keeps the decided status.
    pub fn finish(self, news: Option<(i64, &J)>) -> J {
        let text = match news {
            Some((revision, text)) if revision == self.revision && !text.is_empty() => text,
            _ => &self.status,
        };
        js![self.reason, "\n\n", text]
    }
}

fn evidence(text: Option<&str>) -> Result<J> {
    text.filter(|s| !s.is_empty())
        .map(J::from)
        .ok_or(Error::InvalidQuery)
}

fn paired(revision: u64, f: &Facts, status: &Status) -> Result<()> {
    if i64::try_from(revision) != Ok(status.revision)
        || f.view(None).revision != revision
        || f.sides.code_error.is_some()
        || f.sides.lint_error.is_some()
    {
        return Err(Error::InvalidQuery);
    }
    Ok(())
}

/// Render a fast Speak (or the exhausted guarded End) with exactly its admitted news.
/// The caller still owns report admission, rechecks, and any effects.
pub fn fast(
    report: &Report,
    f: &Facts,
    status: &Status,
    display: &Display,
    news: Option<&J>,
) -> Result<J> {
    let revision = report.revision;
    paired(revision, f, status)?;
    if report.news != news.is_some() || news.is_some_and(J::is_empty) {
        return Err(Error::InvalidQuery);
    }
    let command = display.command;
    let stopped = report
        .stopped_command(command)
        .map(|start| required::stopped(f, revision, start))
        .transpose()?;
    if report.reasons.is_empty() {
        let news = news.ok_or(Error::InvalidQuery)?;
        return Ok(match stopped {
            Some(line) => js![news, "\n", line],
            None => news.clone(),
        });
    }
    let mut lines = vec![];
    for reason in &report.reasons {
        let line = match reason {
            Reason::CurrentFailures => match &f.recorded {
                Some(r) => recorded::known(revision, r)?,
                None => known(revision, &status.known)?,
            },
            Reason::FullSuite => {
                let previous = status.header.last_suite.map_or_else(
                    || "none completed at any revision".into(),
                    |r| format!("the last one completed at revision {}", js::num(r)),
                );
                js![
                    "Squeal policy stop.requireFullSuite is on and ",
                    if f.recorded.is_some() && status.header.awaiting {
                        format!(
                            "a full-suite checkpoint cannot count at revision {revision} while awaiting dependency installation"
                        )
                    } else {
                        format!("no full-suite checkpoint completed at revision {revision}")
                    },
                    format!("; {previous}. `"),
                    reason.command(command).ok_or(Error::InvalidQuery)?,
                    "` starts one."
                ]
            }
            Reason::Required(hold) => required::reason(hold, f, status, command, &[])?,
            Reason::Code => evidence(f.sides.code_reason.as_deref())?,
            Reason::Lint => evidence(f.sides.other_reason.as_deref())?,
            Reason::RevisionChangedThrice => format!(
                "Squeal: the revision changed 3 times while Stop decided, now past revision \
                 {revision}; stop again to decide at the newest."
            )
            .into(),
        };
        lines.push(line);
    }
    lines.extend(stopped);
    let mut text = js::join(&lines, "\n");
    text.push_str("\n\n");
    match news {
        Some(news) => text.push_js(news),
        None => text.push_js(&recorded::fallback(f, status, display)?),
    }
    Ok(text)
}

/// Capture before taking the idle turn. `untold` must follow `facts.untold_indices()`
/// in the paired test snapshot. A later delivery must not supply a replacement status.
pub fn slow(
    hold: &Hold,
    facts: &Facts,
    status: &Status,
    display: &Display,
    untold: &[CheckId],
) -> Result<Decided> {
    paired(hold.revision, facts, status)?;
    if hold.waited_ms.is_none() {
        return Err(Error::InvalidQuery);
    }
    Ok(Decided {
        revision: status.revision,
        reason: required::reason(hold, facts, status, display.command, untold)?,
        status: recorded::fallback(facts, status, display)?,
    })
}
