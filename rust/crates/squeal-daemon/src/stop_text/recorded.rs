//! Stop policy uses witnessed matches against the last inventory. Neither the
//! demoted History header nor those matches establish the files on disk now.
use super::*;
use crate::stop_facts::{Counts, Recorded, RecordedClass, RecordedFailure};
use squeal_hooks::{header::Header, news::MESSAGE_CAP};
use squeal_text::{daemon::Daemon, words::list_paths};

pub(super) fn subject(f: &RecordedFailure, reason: bool) -> J {
    let when = f.observed_at.map_or_else(
        || "observation revision unknown".to_owned(),
        |r| format!("failed at revision {r}"),
    );
    let name = format_check(&f.check);
    let name = if reason {
        name
    } else {
        squeal_text::words::cap(&name, 300.)
    };
    js![name, " (", when, ")"]
}

fn failures(r: &Recorded, reason: bool) -> Result<J> {
    let mut parts = vec![];
    let mut remaining = 5;
    for (class, label) in [
        (RecordedClass::Matched, "matched"),
        (RecordedClass::Pending, "pending"),
        (RecordedClass::Stale, "stale"),
        (RecordedClass::Unknown, "unknown"),
    ] {
        let mut names = Names::default();
        let limit = if reason { 10 } else { remaining };
        for f in r.failures.iter().filter(|f| f.class == class) {
            names.add_up_to(limit, || {
                if !reason {
                    remaining -= 1;
                }
                subject(f, reason)
            });
        }
        if names.empty() {
            if class == RecordedClass::Matched && reason {
                return Err(Error::InvalidQuery);
            }
            continue;
        }
        let mut part = js![names.count("failure"), " (", label, ")"];
        if limit > 0 {
            part.push_js(&js![": ", names.listed()]);
        }
        parts.push(part);
    }
    Ok(js::join(&parts, "; "))
}

pub(super) fn known(revision: u64, r: &Recorded) -> Result<J> {
    Ok(js![
        "Squeal policy stop.blockOnKnownFailures is on. ",
        format!("Against the recorded keys at revision {revision}: "),
        failures(r, true)?,
        "."
    ])
}

fn counts(c: &Counts) -> String {
    format!(
        "{} matched, {} pending, {} stale, {} unknown",
        c.matched, c.pending, c.stale, c.unknown
    )
}

/// Only for the recorded Stop delta's `Header::context` or status line.
/// Raw presence wins over a remembered start (including requested stops).
/// Keep the delivery's independent install evidence. `recorded_lines` owns
/// tier text instead of the default demoted "not run" tier descriptions.
pub fn recorded_header(s: &Status) -> Result<Header> {
    let mut h = Header::decode(&s.raw, false).map_err(|_| Error::InvalidQuery)?;
    h.installed = s.header.installed;
    h.counts = None;
    h.tiers.slow_tier = None;
    h.tiers.group_tiers = None;
    Ok(h)
}

/// The recorded Stop delta's tail, in place of `header::known_lines`. Use
/// with `recorded_header` on the same observation, before admission. Not
/// registration text or input to the delivery effect planner.
pub fn recorded_lines(r: &Recorded, s: &Status, d: &Display) -> Result<Vec<J>> {
    let h = &s.header;
    let mut lines = vec![
        format!(
            "Recorded at revision {}; workspace not verified.",
            s.revision
        )
        .into(),
    ];
    if h.awaiting && matches!(h.daemon, Some(Daemon::Down(_))) {
        let mut wait = J::from("Awaiting dependency installation");
        if !h.missing.is_empty() {
            wait.push_js(&js![" in ", list_paths(&h.missing, 3.)]);
        }
        if let Some(cmd) = &h.install {
            wait.push_js(&js![" (`", cmd, "`)"]);
        }
        lines.push(js![wait, "."]);
    }
    if h.listed || !r.failures.is_empty() {
        let list = failures(r, false)?;
        if list.is_empty() {
            lines.push("Recorded failures: 0.".into());
        } else {
            lines.push(js!["Recorded failures: ", list, "."]);
        }
        lines.push(js![
            "Checks (excluding setup): ",
            counts(&r.checks),
            ". File-level subset: ",
            counts(&r.file_checks),
            ". Listed test files: ",
            counts(&r.files),
            ". `",
            d.command,
            " status` shows details."
        ]);
    }
    lines.extend(tiers(h, d));
    if js::join(&lines, "\n").len_utf16() > MESSAGE_CAP {
        return Err(Error::InvalidQuery);
    }
    Ok(lines)
}

pub(super) fn fallback(f: &Facts, s: &Status, d: &Display) -> Result<J> {
    let Some(r) = &f.recorded else {
        return delivery::status(s, d);
    };
    let h = recorded_header(s)?;
    let parts = h.parts(d, None).map_err(|_| Error::InvalidQuery)?;
    let mut lines = vec![format!("SQUEAL · status at revision {}", s.revision).into()];
    lines.extend(parts.line);
    lines.extend(recorded_lines(r, s, d)?);
    let text = js::join(&lines, "\n");
    if text.len_utf16() > MESSAGE_CAP {
        return Err(Error::InvalidQuery);
    }
    Ok(text)
}

// History folds all unwitnessed-for-now files into `not_run`. That number
// includes recorded matches. Keep the actual listed and pending counts,
// activity and remedies without attributing the remainder to a missed run.
fn tiers(h: &Header, d: &Display) -> Vec<J> {
    use squeal_text::{
        group::{GroupWords, group_tier_text, group_when_text},
        slow::{LaneWords, holds_text, pending_text, slow_runs_when, slow_tier_text},
        views::Lane,
        words::duration_text,
    };
    let t = &h.tiers;
    let listed = |lane: &Lane, words: LaneWords<'_>| {
        js![
            plural(lane.test_files, "test file"),
            " listed; ",
            pending_text(lane.pending, lane.activity.as_ref(), true, &words, d.zone)
        ]
    };
    let mut lines = vec![];
    if let Some(slow) = &t.slow_tier
        && slow.lane.test_files > 0.
    {
        let lane = &slow.lane;
        if lane.not_run == 0. {
            lines.extend(slow_tier_text(t, d.command, d.zone));
        } else {
            let when = lane.stop_wait_ms.map_or_else(
                || format!("Slow tests run {}", slow_runs_when(slow.pauses_only)),
                |ms| {
                    format!(
                        "Stop waits up to {} for them or holds the agent {}",
                        duration_text(ms),
                        holds_text(slow.max_holds)
                    )
                },
            );
            lines.push(js![
                "Slow tier: ",
                listed(lane, LaneWords::Slow(t.slow_slot.as_ref())),
                ". ",
                when,
                "; `",
                d.command,
                " run --slow --wait 60000` waits for results."
            ]);
        }
    }
    for group in t.group_tiers.iter().flatten() {
        let lane = &group.lane;
        if lane.not_run == 0. {
            lines.extend(group_tier_text(group, t.revision, true, d.command, d.zone));
        } else {
            let wait = lane.stop_wait_ms.map_or_else(String::new, |ms| {
                format!(", and Stop waits up to {}", duration_text(ms))
            });
            lines.push(js![
                group.name,
                ": ",
                listed(lane, LaneWords::Group(GroupWords(group))),
                ". Scheduled ",
                group_when_text(group),
                wait,
                "; `",
                d.command,
                " run ",
                group.name,
                " --wait 60000` waits for results."
            ]);
        }
    }
    lines
}
