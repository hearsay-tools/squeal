//! The texts of `src/core/status/focused.ts` status prints: a line per test file whose focused
//! run applies, never counted. The reads (`readStatusFocused`) are the snapshot's `focused`.

use std::collections::HashSet;

use squeal_json::{JsString, quote_js};

use crate::check::CheckId;
use crate::js;
use crate::js::num;
use crate::words::{plural, test_file_text};
use crate::work::focused_views::{Focused, FocusedCheck, FocusedEnd, Phase, RunOutcome};
use crate::work::test_frame::at_text;
use crate::work::views::WorkSnapshot;
use crate::zone::{Zone, time_text};

/// `FOCUSED_SHOWN`: the applying entries status names before "and N more".
pub const FOCUSED_SHOWN: usize = 3;

/// `NAMES_SHOWN`: the failing check names a line gives before "and N more".
const NAMES_SHOWN: usize = 3;

/// `testFileId(file)` of a focused entry's file.
pub(crate) fn file_id(project: &JsString, path: &JsString) -> Vec<u16> {
    let mut id: Vec<u16> = project.units().collect();
    id.push(0);
    id.extend(path.units());
    id
}

/// `FocusTally`: `failed` of `total`, `at_least` when a check left out may have failed too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusTally {
    pub failed: f64,
    pub total: f64,
    pub at_least: bool,
}

/// `focusedTally(run)`: its row's count of every outcome, else the kept checks and the rest.
pub fn focused_tally(run: &Focused) -> FocusTally {
    if let Some([pass, fail, skip]) = run.outcomes {
        return FocusTally {
            failed: fail,
            total: pass + fail + skip,
            at_least: false,
        };
    }
    let failed = run
        .checks
        .iter()
        .filter(|c| c.outcome == RunOutcome::Fail)
        .count();
    FocusTally {
        failed: failed as f64,
        total: run.checks.len() as f64 + run.more,
        at_least: run.more > 0.0,
    }
}

/// `ownName(c)`: its full name, or the printed name of a file-level check.
fn own_name(c: &FocusedCheck) -> JsString {
    match &c.check {
        CheckId::Test { full_name, .. } => full_name.clone(),
        _ => c.name.clone(),
    }
}

/// `textsText(texts)`: `"a", "b"`, each as `JSON.stringify` writes it.
pub fn texts_text(texts: &[JsString]) -> JsString {
    let quoted: Vec<JsString> = texts.iter().map(|t| quote_js(t).into()).collect();
    js::join(&quoted, ", ")
}

/// `focusedOutcomeText(entry)`: what a focused run found, how it ended, or that it runs.
pub fn focused_outcome_text(entry: &Focused, zone: &dyn Zone) -> JsString {
    if entry.ended_at.is_none() {
        return js![
            "running since ",
            time_text(entry.started_at, zone),
            " (focused: ",
            texts_text(&entry.texts),
            ")"
        ];
    }
    let completed = entry.end == Some(FocusedEnd::Completed);
    if completed && entry.matched == Some(0.0) {
        return no_match_text(entry);
    }
    let tally = focused_tally(entry);
    let names: Vec<JsString> = entry
        .checks
        .iter()
        .filter(|c| c.outcome == RunOutcome::Fail)
        .take(NAMES_SHOWN)
        .map(own_name)
        .collect();
    let shown = names.len() as f64;
    let rest = if tally.failed > shown {
        format!(" and {} more", num(tally.failed - shown))
    } else {
        String::new()
    };
    let of = if tally.at_least {
        format!("the {} kept of {}", entry.checks.len(), num(tally.total))
    } else {
        num(tally.total)
    };
    let not_kept = if tally.at_least {
        format!("; {} more not kept", num(entry.more))
    } else {
        String::new()
    };
    let named = if names.is_empty() {
        JsString::new()
    } else {
        js![" (", js::join(&names, ", "), rest, ")"]
    };
    let word = if tally.total == 1.0 {
        "check"
    } else {
        "checks"
    };
    let counted = js![
        num(tally.failed),
        " of ",
        of,
        " selected ",
        word,
        " FAIL",
        named,
        not_kept
    ];
    if completed {
        return counted;
    }
    let end = entry.end.map_or("null", FocusedEnd::name);
    let why = entry
        .reason
        .as_ref()
        .map_or(JsString::new(), |r| js![": ", r]);
    if tally.total == 0.0 {
        js![end, why]
    } else {
        js![end, why, "; ", counted]
    }
}

/// `noMatchText(entry)`: `no check holds "x" (the run collected 78 checks)`.
pub fn no_match_text(entry: &Focused) -> JsString {
    let collected = entry.collected.map_or(String::new(), |c| {
        format!(" (the run collected {})", plural(c, "check"))
    });
    js!["no check holds ", texts_text(&entry.texts), collected]
}

/// `focusedCheckLines(checks, more, indent)`: each check on its own lines, then the rest.
pub fn focused_check_lines(checks: &[FocusedCheck], more: f64, indent: &str) -> Vec<JsString> {
    let mut lines = Vec::new();
    for c in checks {
        let outcome = match c.outcome {
            RunOutcome::Fail => "FAIL",
            other => other.name(),
        };
        lines.push(js![indent, outcome, "  ", own_name(c)]);
        if let Some(summary) = &c.summary
            && !summary.is_empty()
        {
            lines.push(js![indent, "      ", summary]);
        }
        if let Some(location) = &c.location {
            lines.push(js![indent, "      ", at_text(location, None)]);
        }
    }
    if more != 0.0 {
        lines.push(js![indent, "and ", num(more), " more selected checks"]);
    }
    lines
}

/// `focusedLines(s, full)`: a line per test file whose focused entry applies, the newest
/// `FOCUSED_SHOWN` first, then `and N more`; with `full`, its selected checks.
pub fn focused_lines(s: &WorkSnapshot, full: bool, zone: &dyn Zone) -> Vec<JsString> {
    let applying: Vec<&Focused> = s.focused.iter().flatten().filter(|e| e.applies).collect();
    if applying.is_empty() {
        return vec![];
    }
    let running: HashSet<Vec<u16>> = s
        .pending_test_files
        .iter()
        .flat_map(|p| &p.running.files)
        .map(|f| file_id(&f.project, &f.path))
        .collect();
    let shown = &applying[applying.len().saturating_sub(FOCUSED_SHOWN)..];
    let mut lines = Vec::new();
    for entry in shown.iter().rev() {
        let phase = match entry.phase {
            Some(phase) => phase,
            None if running.contains(&file_id(&entry.test_file.project, &entry.test_file.path)) => {
                Some(Phase::Running)
            }
            None => Some(Phase::Queued),
        };
        let own = match phase {
            Some(Phase::Running) => "running",
            Some(Phase::Queued) => "queued",
            None => "not queued",
        };
        lines.push(js![
            "Focused (not counted): ",
            test_file_text(&entry.test_file),
            " at revision ",
            num(entry.revision),
            ": ",
            focused_outcome_text(entry, zone),
            "; its own run is ",
            own,
            "."
        ]);
        if full {
            lines.extend(focused_check_lines(&entry.checks, entry.more, "  "));
        }
    }
    let more = applying.len() - shown.len();
    if more > 0 {
        lines.push(format!("  and {more} more").into());
    }
    lines
}
