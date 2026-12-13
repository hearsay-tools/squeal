//! Fast Stop has one body. Reserve its surrounding text before asking a
//! registration to pack failures. Never repack an already prepared delta.
use super::*;
use crate::lifecycle::Lines;
use squeal_hooks::{Answer, Harness, header::MESSAGE_CAP};

struct Frame {
    before: J,
    after: J,
}

impl Frame {
    fn new(report: &Report, f: &Facts, status: &Status, display: &Display) -> Result<Self> {
        paired(report.revision, f, status)?;
        let notice = report
            .stopped_command(display.command)
            .map(|start| required::stopped(f, report.revision, start))
            .transpose()?;
        if report.reasons.is_empty() {
            if !report.news {
                return Err(Error::InvalidQuery);
            }
            return Ok(Self {
                before: J::new(),
                after: notice.map_or_else(J::new, |line| js!["\n", line]),
            });
        }
        let mut lines = policy_lines(report, f, status, display.command)?;
        lines.extend(notice);
        Ok(Self {
            before: js![js::join(&lines, "\n"), "\n\n"],
            after: J::new(),
        })
    }

    fn room(&self, harness: Harness) -> usize {
        limit(harness).map_or(MESSAGE_CAP, |max| {
            max.saturating_sub(self.before.len_utf16() + self.after.len_utf16())
        })
    }

    fn finish(mut self, body: &J) -> Result<J> {
        if body.is_empty() {
            return Err(Error::InvalidQuery);
        }
        self.before.push_js(body);
        self.before.push_js(&self.after);
        Ok(self.before)
    }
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
    if report.news != news.is_some() {
        return Err(Error::InvalidQuery);
    }
    let frame = Frame::new(report, f, status, display)?;
    match news {
        Some(news) => frame.finish(news),
        None => frame.finish(&recorded::fallback(f, status, display)?),
    }
}

// Stop uses Block/Continue, never a skill-bearing context, on capped hosts.
fn limit(harness: Harness) -> Option<usize> {
    match harness {
        Harness::Codex => Some(8_000),
        Harness::Antigravity => Some(MESSAGE_CAP),
        Harness::ClaudeCode | Harness::Pi | Harness::OpenCode => None,
    }
}

/// First Stop only. Use the original seed's complete render with visible
/// side lines, no primer. Encode the reply with the real pin before commit.
/// No news means a policy-only block with this observation's own status.
pub fn admit_fast(
    harness: Harness,
    report: &Report,
    f: &Facts,
    status: &Status,
    display: &Display,
    render: impl FnOnce(usize) -> Result<J>,
) -> Result<Answer> {
    let frame = Frame::new(report, f, status, display)?;
    let body = if report.news {
        let room = frame.room(harness);
        if room == 0 {
            return Err(Lines::refused_answer());
        }
        let body = render(room)?;
        if body.len_utf16() > room {
            return Err(Lines::refused_answer());
        }
        body
    } else {
        let status = recorded::fallback(f, status, display)?;
        if status.len_utf16() > MESSAGE_CAP {
            return Err(Error::InvalidQuery);
        }
        status
    };
    fast_answer(
        harness,
        Some((frame.finish(&body)?, !report.reasons.is_empty())),
    )
}

/// Debtless first Stop only. Give the same seed the strict budget (possibly
/// zero) for complete forms, then let its renderer use the TS 10k preview.
/// The shell caps the final frame once. The caller must still check the wire.
pub fn admit_first(
    harness: Harness,
    report: &Report,
    f: &Facts,
    status: &Status,
    display: &Display,
    render_first_stop: impl FnOnce(usize) -> Result<J>,
) -> Result<Answer> {
    let frame = Frame::new(report, f, status, display)?;
    let body = if report.news {
        render_first_stop(frame.room(harness))?
    } else {
        recorded::fallback(f, status, display)?
    };
    host_answer(
        harness,
        Some((frame.finish(&body)?, !report.reasons.is_empty())),
    )
}

/// Also guard pre-rendered deltas and exhausted guarded Ends, before a
/// receipt is offered or a hold spent. Child suppression arrives as None.
pub(crate) fn fast_answer(harness: Harness, speech: Option<(J, bool)>) -> Result<Answer> {
    if let Some((text, _)) = &speech
        && limit(harness).is_some_and(|max| text.len_utf16() > max)
    {
        return Err(Lines::refused_answer());
    }
    host_answer(harness, speech)
}

/// Preserve the action on host overflow, not malformed framing. Only the
/// client applies the final cut; the wire still carries the entire answer.
pub(crate) fn host_answer(harness: Harness, speech: Option<(J, bool)>) -> Result<Answer> {
    use Harness::*;
    if let Some((text, _)) = &speech
        && limit(harness).is_some()
    {
        // shell::output::cap strips a final paragraph break, even under
        // budget. A Stop always begins with a nonempty headline or reason.
        let n = text.len_utf16();
        let blank = [u16::from(b'\n'); 2];
        if text.units().take(2).eq(blank) || text.units().skip(n.saturating_sub(2)).eq(blank) {
            return Err(Error::InvalidQuery);
        }
    }
    Ok(match (harness, speech) {
        (OpenCode | Pi, s) => Answer::Report(s.map(|s| s.0)),
        (_, None) => Answer::Silent,
        (ClaudeCode, Some((text, false))) => Answer::Context(text),
        (Antigravity, Some((text, _))) => Answer::Continue(text),
        (_, Some((text, _))) => Answer::Block(text),
    })
}
