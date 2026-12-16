//! Compact host JSON, not the socket envelope. Cut text before quoting, in UTF-16.
use super::{Answer, Call, Entry, Event, Fault, Harness, JsString, Stream};
use crate::header::{MESSAGE_CAP, OPENING, PRIMER_CAP};
use squeal_json::{array, object, to_string};
use squeal_text::js;

const LF: u16 = b'\n' as u16;
const BREAK: [u16; 2] = [LF, LF];

pub(super) fn limit(harness: Harness) -> usize {
    if harness == Harness::Codex {
        8_000
    } else {
        MESSAGE_CAP
    }
}

pub(super) fn skill_line(path: &JsString) -> JsString {
    js![
        "Squeal's skill for this session, kept across plugin updates: `",
        path,
        "`."
    ]
}

pub(super) fn trailing_primer(units: &[u16]) -> &[u16] {
    // trailingPrimer("\n\n" + text): a primer alone counts for capping, but
    // registeredSkillLine requires the paragraph break in the original text.
    let last = units
        .windows(2)
        .rposition(|w| w == BREAK)
        .map_or(0, |p| p + 2);
    let paragraph = &units[last..];
    if paragraph.len() <= PRIMER_CAP
        && !paragraph.contains(&LF)
        && paragraph.starts_with(&OPENING.encode_utf16().collect::<Vec<_>>())
    {
        paragraph
    } else {
        &[]
    }
}

fn cap(
    text: &JsString,
    harness: Harness,
    command: &JsString,
    skill: Option<&JsString>,
    start: bool,
) -> JsString {
    let limit = limit(harness);
    let units: Vec<_> = text.units().collect();
    let primer = trailing_primer(&units);
    let head = &units[..units.len() - primer.len()];
    let head = head.strip_suffix(&BREAK).unwrap_or(head);
    let mut tail = Vec::new();
    if let Some(path) =
        skill.filter(|_| start || (primer.len() < units.len() && !primer.is_empty()))
    {
        if !head.is_empty() {
            tail.extend(BREAK);
        }
        tail.extend(skill_line(path).units());
    }
    if !primer.is_empty() {
        if !tail.is_empty() || !head.is_empty() {
            tail.extend(BREAK);
        }
        tail.extend(primer);
    }
    let mut out = if head.len() + tail.len() <= limit {
        head.to_vec()
    } else {
        let who = if harness == Harness::Codex {
            "a Codex"
        } else {
            "an Antigravity"
        };
        let cut = js![
            "\nSQUEAL · cut to fit ",
            who,
            " hook; `",
            command,
            " status` has the rest."
        ];
        let reserved = tail.len() + cut.len_utf16();
        // Negative slice(0, room) counts from the end, even for long display commands.
        let room = limit
            .checked_sub(reserved)
            .unwrap_or_else(|| head.len().saturating_sub(reserved - limit));
        let start = &head[..room.min(head.len())];
        let line = start
            .iter()
            .rposition(|u| *u == LF)
            .filter(|n| *n > 0)
            .unwrap_or(start.len());
        let mut out = start[..line].to_vec();
        out.extend(cut.units());
        out
    };
    out.extend(tail);
    JsString::from_utf16(out)
}

/// Preserve the complete decision until after assembly, then project only
/// capped Stop hosts whose answer risks overflowing the socket. A JSON unit
/// costs at most six bytes; leave ample room for both fixed-size tokens.
/// The final envelope (including any receipt) still needs normal admission.
/// Claude has no cut. Never feed an over-limit negative-slice result back
/// through cap: leave the original intact for the shell or refuse at encode.
pub fn stop_for_wire(harness: Harness, command: &JsString, mut answer: Answer) -> Answer {
    let text = match (harness, &mut answer) {
        (Harness::Codex, Answer::Block(text)) | (Harness::Antigravity, Answer::Continue(text)) => {
            text
        }
        _ => return answer,
    };
    if text.len_utf16() > (crate::MAX_REPLY_BYTES - 256) / 6 {
        let projected = cap(text, harness, command, None, false);
        if projected.len_utf16() <= limit(harness) {
            *text = projected;
        }
    }
    answer
}

/// No stream is touched for silence. Reject a mismatched reply before offering any bytes.
pub(super) fn render(
    entry: Entry,
    c: &Call,
    answer: Answer,
) -> Result<Option<(Stream, String)>, Fault> {
    use Answer::*;
    use Harness::*;
    let codex = c.harness == Codex;
    let claude = c.harness == ClaudeCode;
    let capped = |s: JsString, context: bool| {
        if claude {
            s
        } else {
            cap(
                &s,
                c.harness,
                c.command,
                c.skill.filter(|_| context),
                entry == Entry::Start,
            )
        }
    };
    let invalid = Fault("unexpected hook answer");
    let json = match (c.event, answer) {
        (_, Silent) => return Ok(None),
        (Event::Wait { .. }, Wake(s)) if claude => {
            return Ok(Some((Stream::Err, s.to_string_lossy().into_owned())));
        }
        (Event::Before { .. }, Deny(s)) => {
            let reason = capped(s, false);
            if c.harness == Antigravity {
                object! {"decision"=>"deny", "reason"=>reason}
            } else {
                object! {"hookSpecificOutput" => object! {
                    "hookEventName" => "PreToolUse", "permissionDecision" => "deny",
                    "permissionDecisionReason" => reason,
                }}
            }
        }
        (
            Event::Stop { guarded: false, .. }
            | Event::StopSlow { guarded: false }
            | Event::SubagentStop { fork: false, .. },
            Block(s),
        ) if claude || codex => {
            object! {"decision"=>"block", "reason"=>capped(s,false)}
        }
        (Event::Stop { guarded: false, .. } | Event::StopSlow { guarded: false }, Continue(s))
            if c.harness == Antigravity =>
        {
            object! {"decision"=>"continue", "reason"=>capped(s,false)}
        }
        (_, Context(s)) => {
            let text = capped(s, true);
            if c.harness == Antigravity && matches!(entry, Entry::Start | Entry::Invocation) {
                object! {"injectSteps"=>array![object! {"systemMessage"=>object! {"systemMessage"=>text}}]}
            } else {
                let event = if claude
                    && !matches!(c.event, Event::SubagentStop { fork: true, .. })
                    && matches!(
                        entry,
                        Entry::Start | Entry::Prompt | Entry::Batch | Entry::Stop
                    ) {
                    c.input.event_name.clone().ok_or(invalid)?
                } else if codex {
                    match entry {
                        Entry::Start => "SessionStart",
                        Entry::ChildStart => "SubagentStart",
                        Entry::Prompt => "UserPromptSubmit",
                        Entry::Post => "PostToolUse",
                        _ => return Err(invalid),
                    }
                    .into()
                } else {
                    return Err(invalid);
                };
                object! {"hookSpecificOutput"=>object! {"hookEventName"=>event, "additionalContext"=>text}}
            }
        }
        _ => return Err(invalid),
    };
    Ok(Some((Stream::Out, to_string(&json))))
}
