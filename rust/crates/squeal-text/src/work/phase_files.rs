//! `phaseLines` (`src/core/status/phase-files.ts`): which test files run and which wait. The
//! lists (`pendingTestFilesOf`) are the snapshot's `pendingTestFiles`.

use std::collections::{HashMap, HashSet};

use squeal_json::JsString;

use crate::js;
use crate::js::{js_max, num};
use crate::views::TestFileRef;
use crate::words::{plural, test_file_text};
use crate::work::focused::{file_id, texts_text};
use crate::work::focused_views::{Focused, Phase};
use crate::work::views::WorkSnapshot;

/// `RUNNING_FILES_SHOWN`: the running files the text names.
pub const RUNNING_FILES_SHOWN: usize = 10;

/// `QUEUED_FILES_SHOWN`: the queued files the text names before "and N more".
pub const QUEUED_FILES_SHOWN: usize = 5;

fn id(f: &TestFileRef) -> Vec<u16> {
    file_id(&f.project, &f.path)
}

/// `phaseLines(s)`: `Running: 5 test files: ...` and `Queued: ...`, each when its phase has a
/// file. A file whose focused run is in flight is named among the running ones.
pub fn phase_lines(s: &WorkSnapshot) -> Vec<JsString> {
    let Some(pending) = &s.pending_test_files else {
        return vec![];
    };
    let flying: Vec<&Focused> = s
        .focused
        .iter()
        .flatten()
        .filter(|e| e.applies && e.ended_at.is_none())
        .collect();
    // `new Map(entries)`: a later entry of one file replaces an earlier one.
    let marks: HashMap<Vec<u16>, JsString> = flying
        .iter()
        .map(|e| {
            let mark = js![" (focused: ", texts_text(&e.texts), ")"];
            (id(&e.test_file), mark)
        })
        .collect();
    let listed_queued: HashSet<Vec<u16>> = pending.queued.files.iter().map(id).collect();
    // A payload before `phase` moves only a file it names as queued.
    let phase_of = |e: &Focused| -> Option<Phase> {
        match e.phase {
            Some(phase) => phase,
            None if listed_queued.contains(&id(&e.test_file)) => Some(Phase::Queued),
            None => Some(Phase::Running),
        }
    };
    let moved: Vec<TestFileRef> = flying
        .iter()
        .filter(|e| phase_of(e) != Some(Phase::Running))
        .map(|e| e.test_file.clone())
        .collect();
    let moved_ids: HashSet<Vec<u16>> = moved.iter().map(id).collect();
    let past_named = flying
        .iter()
        .filter(|e| {
            phase_of(e) == Some(Phase::Queued) && !listed_queued.contains(&id(&e.test_file))
        })
        .count();
    let running: Vec<TestFileRef> = moved
        .into_iter()
        .chain(pending.running.files.iter().cloned())
        .collect();
    let queued: Vec<TestFileRef> = pending
        .queued
        .files
        .iter()
        .filter(|f| !moved_ids.contains(&id(f)))
        .cloned()
        .collect();
    let queued_omitted = js_max(0.0, pending.queued.omitted - past_named as f64);
    let mut lines = phase_line(
        "Running",
        &running,
        pending.running.omitted,
        RUNNING_FILES_SHOWN,
        &marks,
    );
    lines.extend(phase_line(
        "Queued",
        &queued,
        queued_omitted,
        QUEUED_FILES_SHOWN,
        &marks,
    ));
    lines
}

fn phase_line(
    label: &str,
    files: &[TestFileRef],
    omitted: f64,
    shown: usize,
    marks: &HashMap<Vec<u16>, JsString>,
) -> Vec<JsString> {
    let total = files.len() as f64 + omitted;
    if total == 0.0 {
        return vec![];
    }
    let names: Vec<JsString> = files
        .iter()
        .take(shown)
        .map(|f| {
            let mark = marks.get(&id(f)).cloned().unwrap_or_default();
            js![test_file_text(f), mark]
        })
        .collect();
    let more = total - names.len() as f64;
    let rest = if more > 0.0 {
        format!(" and {} more", num(more))
    } else {
        String::new()
    };
    vec![js![
        label,
        ": ",
        plural(total, "test file"),
        ": ",
        js::join(&names, ", "),
        rest
    ]]
}
