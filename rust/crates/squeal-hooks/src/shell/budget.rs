//! Reserve host-only paragraphs before choosing which registration blocks fit.
//!
//! TS `withPrimer` budgets 10k, then `capContext` can replace the disclosure
//! and `why` action with a generic cut line. Here `render_complete` gets the
//! smaller limit first. Keep the same shell bytes for ordinary cases. Refuse
//! rather than pay if the disclosure cannot fit or skill placement is ambiguous.
//! No change to the shell cut itself. For Stop block/continue there is no skill:
//! the owner must budget policy text and separators within 8k Codex / 10k shared.
use super::{Event, Harness, JsString, Prepare, output};
use crate::header::{self, MESSAGE_CAP, RenderError};

fn skill(harness: Harness, p: &Prepare) -> Option<&JsString> {
    p.skill
        .as_ref()
        .filter(|_| matches!(harness, Harness::Codex | Harness::Antigravity))
}

fn room(harness: Harness, p: &Prepare, primer_cost: usize) -> Result<usize, RenderError> {
    let mut room = output::limit(harness) - primer_cost;
    // Codex session-start with agent_id and subagent-start can both produce
    // SubagentStart { source: None }. Only the former always adds the skill.
    // Reserve for either entry even if this particular debt has no primer.
    let start = matches!(p.event, Event::Start { .. } | Event::SubagentStart { .. });
    if (start || primer_cost > 0)
        && let Some(path) = skill(harness, p)
    {
        room = room
            .checked_sub(output::skill_line(path).len_utf16() + 2)
            .ok_or(RenderError::Incomplete)?;
    }
    Ok(room)
}

/// UTF-16 units for a nonempty registration head, not a delta or Stop policy.
/// Use the owed primer bit, not a default inferred from today's event. Shims
/// have no shell cut or skill insertion. Their separate cached primer is not
/// part of the registration message. Size alone cannot authorize payment:
/// use `registration_with_tail` for the final paragraph check.
pub fn registration_budget(
    harness: Harness,
    p: &Prepare,
    stored_primer: bool,
) -> Result<usize, RenderError> {
    let primer_cost = if stored_primer {
        header::primer(harness, &p.command).len_utf16() + 2
    } else {
        0
    };
    room(harness, p, primer_cost)
}

/// Pass `render_complete` here before offering payment. Return pre-shell
/// text: only the adapter inserts the retained skill, before the primer.
pub fn registration_with_tail(
    harness: Harness,
    p: &Prepare,
    stored_primer: bool,
    render: impl FnOnce(usize) -> Result<JsString, RenderError>,
) -> Result<JsString, RenderError> {
    let mut primer_cost = 0;
    let text = header::with_tail(harness, &p.command, stored_primer, |shared| {
        primer_cost = MESSAGE_CAP - shared;
        let max = room(harness, p, primer_cost)?;
        let head = render(max)?;
        if head.is_empty() || head.len_utf16() > max {
            return Err(RenderError::Incomplete);
        }
        Ok(head)
    })?;
    if skill(harness, p).is_some() {
        // A final line in the report could look like a primer, or a newline
        // in a display command could break one. Never insert an unbudgeted
        // skill or let the adapter put it inside the report or command.
        let units: Vec<_> = text.units().collect();
        let expected = primer_cost.saturating_sub(2);
        if output::trailing_primer(&units).len() != expected {
            return Err(RenderError::Incomplete);
        }
    }
    Ok(text)
}
