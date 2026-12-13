//! Reserve host-only paragraphs before choosing which registration blocks fit.
use super::{Event, Harness, JsString, Prepare, output};
use crate::header::{self, RenderError};

/// UTF-16 units for a nonempty registration head, not a delta or Stop policy.
/// Use the owed primer bit, not a default inferred from today's event. Shims
/// have no shell cut or skill insertion. Their separate cached primer is not
/// part of the registration message.
pub fn registration_budget(
    harness: Harness,
    p: &Prepare,
    stored_primer: bool,
) -> Result<usize, RenderError> {
    let mut room = output::limit(harness);
    if stored_primer {
        let primer = header::primer(harness, &p.command);
        room -= primer.len_utf16() + 2;
    }
    // Codex session-start with agent_id and subagent-start can both produce
    // SubagentStart { source: None }. Only the former always adds the skill.
    // Reserve for either entry even if this particular debt has no primer.
    let start = matches!(p.event, Event::Start { .. } | Event::SubagentStart { .. });
    if matches!(harness, Harness::Codex | Harness::Antigravity)
        && (start || stored_primer)
        && let Some(path) = &p.skill
    {
        room = room
            .checked_sub(output::skill_line(path).len_utf16() + 2)
            .ok_or(RenderError::Incomplete)?;
    }
    Ok(room)
}

/// Pass `render_complete` here before offering payment. Return pre-shell
/// text: only the adapter inserts the retained skill, before the primer.
pub fn registration_with_tail(
    harness: Harness,
    p: &Prepare,
    stored_primer: bool,
    render: impl FnOnce(usize) -> Result<JsString, RenderError>,
) -> Result<JsString, RenderError> {
    let max = registration_budget(harness, p, stored_primer)?;
    header::with_tail(harness, &p.command, stored_primer, |_| {
        let text = render(max)?;
        if text.is_empty() || text.len_utf16() > max {
            return Err(RenderError::Incomplete);
        }
        Ok(text)
    })
}
