//! The detail block `squeal status --full` adds (`detailLines`, `src/core/status/status-detail.ts`,
//! row 011-29), and the `More:` line's parts naming what it holds (`hiddenParts`): the worktree,
//! the daemon, inheritance and its sources, imports, the test files without checks and without
//! a result, the runtime files, the closure method, the store schema and the notes.
//!
//! The daemon's texts are `crate::daemon`'s (row 032-19). `new Date(t).toISOString()` throws for
//! a time out of range, and so the lines that print one return [`InvalidTime`]. `foldedText`
//! sorts command lines with `localeCompare`, whose collation is the environment's: it is
//! injected ([`Collate`]), as the zone is.

use std::cmp::Ordering;

use squeal_json::{JsString, Value};
use squeal_zone::iso::iso_string;

use crate::daemon::{
    DEATH_CAUSE, Daemon, InvalidTime, Stop, age_text, death_text, hold_across_edits_text,
    late_heartbeat_detail, short_text, start_stopped_text, stop_of, stopping_text,
    until_start_text,
};
use crate::decode::{Decoded, Fields, list, number, one_of, text, texts};
use crate::detail::checks::parts_suffix;
use crate::detail::commit::{CommitLine, commit_hidden_parts};
use crate::detail::identity::{IdentityView, short_commit, worktree_line};
use crate::detail::imports::{ImportStatus, import_lines};
use crate::detail::runtime::{RuntimeFilesStatus, runtime_files_lines};
use crate::detail::unknown_files::{UnknownTestFiles, unknown_files_lines};
use crate::js;
use crate::js::{js_max, num};
use crate::words::plural;

/// `a.localeCompare(b)` in the environment's collation (production: `squeal_code::Collation`).
pub trait Collate {
    fn compare(&self, a: &JsString, b: &JsString) -> Ordering;
}

impl<F: Fn(&JsString, &JsString) -> Ordering> Collate for F {
    fn compare(&self, a: &JsString, b: &JsString) -> Ordering {
        self(a, b)
    }
}

/// `InheritedSource`'s fields the line reads.
#[derive(Debug, Clone, PartialEq)]
pub struct InheritedSource {
    pub worktree_id: JsString,
    pub worktree_root: Option<JsString>,
    pub commit: Option<JsString>,
    pub count: f64,
    pub file_level_count: Option<f64>,
}

impl InheritedSource {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(InheritedSource {
            worktree_id: f.req("worktreeId", text)?,
            worktree_root: f.nullable("worktreeRoot", text)?,
            commit: f.nullable("commit", text)?,
            count: f.req("count", number)?,
            file_level_count: f.opt("fileLevelCount", number)?,
        })
    }
}

/// `DaemonNote`'s fields the notes read.
#[derive(Debug, Clone, PartialEq)]
pub struct DaemonNote {
    pub at: f64,
    pub revision: Option<f64>,
    pub text: JsString,
    /// `stopped`: what was stopped and each process's command line.
    pub stopped: Option<(JsString, Vec<JsString>)>,
    pub exit_of: Option<JsString>,
}

impl DaemonNote {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let stopped = |v: &Value, w: &str| {
            let s = Fields::of(v, w)?;
            Ok((s.req("what", text)?, s.req("commands", texts)?))
        };
        Ok(DaemonNote {
            at: f.req("at", number)?,
            revision: f.nullable("revision", number)?,
            text: f.req("text", text)?,
            stopped: f.opt("stopped", stopped)?,
            exit_of: f.opt("exitOf", text)?,
        })
    }
}

/// The snapshot fields the detail block and the `More:` line read.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailView {
    pub identity: IdentityView,
    pub inherited_count: f64,
    pub inherited_sources: Vec<InheritedSource>,
    pub inherited_file_level_count: Option<f64>,
    pub imported_count: Option<f64>,
    pub imports: Option<Vec<ImportStatus>>,
    /// `breakdown.testFilesWithoutChecks`.
    pub without_checks: f64,
    /// `testFilesWithoutChecks`: `pending` and `unknown`.
    pub without_checks_by_class: (f64, f64),
    pub unknown_test_files: Option<UnknownTestFiles>,
    pub runtime_files: Option<RuntimeFilesStatus>,
    pub closure_method: &'static str,
    pub store_schema_version: f64,
    pub notes: Vec<JsString>,
    pub daemon_notes: Vec<DaemonNote>,
    pub commit_line: Option<CommitLine>,
}

/// `ClosureMethod`'s one value.
const CLOSURE_METHOD: &str = "static imports plus declared inputs";

impl DetailView {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let (inherited_count, inherited_sources) = f.req("inherited", |v, w| {
            let i = Fields::of(v, w)?;
            Ok((
                i.req("count", number)?,
                i.req("sources", |v, w| list(v, w, InheritedSource::decode))?,
            ))
        })?;
        let by_class = |v: &Value, w: &str| {
            let c = Fields::of(v, w)?;
            Ok((c.req("pending", number)?, c.req("unknown", number)?))
        };
        Ok(DetailView {
            identity: IdentityView::decode(value, what)?,
            inherited_count,
            inherited_sources,
            inherited_file_level_count: f.opt("inheritedFileLevelCount", number)?,
            imported_count: f.opt("importedCount", number)?,
            imports: f.opt("imports", |v, w| list(v, w, ImportStatus::decode))?,
            without_checks: f.req("breakdown", |v, w| {
                Fields::of(v, w)?.req("testFilesWithoutChecks", number)
            })?,
            without_checks_by_class: f.req("testFilesWithoutChecks", by_class)?,
            unknown_test_files: f.opt("unknownTestFiles", UnknownTestFiles::decode)?,
            runtime_files: f.opt("runtimeFiles", RuntimeFilesStatus::decode)?,
            closure_method: f.req("closureMethod", |v, w| {
                one_of(v, w, &[(CLOSURE_METHOD, CLOSURE_METHOD)])
            })?,
            store_schema_version: f.req("storeSchemaVersion", number)?,
            notes: f.req("notes", texts)?,
            daemon_notes: f.req("daemonNotes", |v, w| list(v, w, DaemonNote::decode))?,
            commit_line: f.opt("commitLine", CommitLine::decode)?,
        })
    }
}

/// `detailLines(s, now, command, allNotes)`.
pub fn detail_lines(
    s: &DetailView,
    now: f64,
    command: &JsString,
    all_notes: bool,
    collate: &dyn Collate,
) -> Result<Vec<JsString>, InvalidTime> {
    let mut out = vec![worktree_line(&s.identity), daemon_line(s, now, command)?];
    out.push(inherited_line(s).into());
    out.extend(s.inherited_sources.iter().map(|source| {
        let from = source
            .worktree_root
            .clone()
            .unwrap_or_else(|| source.worktree_id.clone());
        js![
            "  ",
            num(source.count),
            parts_suffix(source.count, source.file_level_count, None),
            " from ",
            from,
            " at ",
            short_commit(source.commit.as_ref())
        ]
    }));
    out.extend(import_lines(s.imports.as_deref()));
    if s.without_checks != 0.0 {
        let (pending, unknown) = s.without_checks_by_class;
        out.push(
            format!(
                "Test files without checks: {} pending, {} unknown",
                num(pending),
                num(unknown)
            )
            .into(),
        );
    }
    out.extend(unknown_files_lines(s.unknown_test_files.as_ref()));
    out.extend(runtime_files_lines(s.runtime_files.as_ref()));
    out.push(format!("Closure method: {}", s.closure_method).into());
    out.push(format!("Store schema: {}", num(s.store_schema_version)).into());
    out.extend(notes_lines(s, command, all_notes, collate)?);
    Ok(out)
}

/// `hiddenParts(s, command)`: what the detail block holds beyond the worktree and daemon, each
/// only with content.
pub fn hidden_parts(
    s: &DetailView,
    command: &JsString,
    collate: &dyn Collate,
) -> Result<Vec<String>, InvalidTime> {
    let mut ids: Vec<&JsString> = Vec::new();
    for source in &s.inherited_sources {
        if !ids.contains(&&source.worktree_id) {
            ids.push(&source.worktree_id);
        }
    }
    let unknown = s.unknown_test_files.as_ref().map_or(0.0, |u| u.total);
    let notes = js_max(
        0.0,
        notes_lines(s, command, false, collate)?.len() as f64 - 1.0,
    );
    let mut parts = vec!["the worktree and daemon".to_owned()];
    if s.inherited_count != 0.0 {
        parts.push(format!(
            "the {} inherited from {}",
            plural(s.inherited_count, "current result"),
            plural(ids.len() as f64, "worktree")
        ));
    }
    if unknown != 0.0 {
        parts.push(format!(
            "the {} without a result one by one",
            plural(unknown, "test file")
        ));
    }
    parts.extend(commit_hidden_parts(s.commit_line.as_ref()));
    if notes != 0.0 {
        parts.push(plural(notes, "note"));
    }
    Ok(parts)
}

/// `inheritedLine(s)`: where current results come from, never reading as nothing current.
fn inherited_line(s: &DetailView) -> String {
    let imported = s.imported_count.unwrap_or(0.0) > 0.0;
    if s.inherited_count == 0.0 && imported {
        return "Inherited from other worktrees: none".to_owned();
    }
    if s.inherited_count == 0.0 {
        return "Inherited from other worktrees: none (every current result here was run in this worktree)".to_owned();
    }
    format!(
        "Inherited from other worktrees: {}{}",
        plural(s.inherited_count, "current result"),
        parts_suffix(s.inherited_count, s.inherited_file_level_count, None)
    )
}

/// `daemonLine(s, now, command)`.
fn daemon_line(s: &DetailView, now: f64, command: &JsString) -> Result<JsString, InvalidTime> {
    let daemon = &s.identity.daemon;
    if let Some(stopping) = daemon.stopping() {
        let age = age_text(now - stopping.since);
        return Ok(js![
            "Daemon: ",
            stopping_text(stopping, command, Some(&age))?
        ]);
    }
    let down = match daemon {
        Daemon::Alive(alive) => {
            let running = format!(
                "Daemon: running, last heartbeat {} ago",
                age_text(now - alive.last_heartbeat_at)
            );
            return Ok(match &alive.short {
                None => running.into(),
                Some(short) => js![running, "; ", short_text(short, command)?],
            });
        }
        Daemon::Down(down) => down,
    };
    match stop_of(Some(daemon)) {
        Some(Stop::UntilStart) => {
            return Ok(js![
                "Daemon: ",
                until_start_text(command),
                "; no edit or Git operation starts one; run `",
                command,
                " start` to validate again"
            ]);
        }
        Some(Stop::UntilEdit) => {
            return Ok(js![
                "Daemon: stopped by request (`",
                command,
                " stop`); a hook starts one at the next edit, or run `",
                command,
                " start`. ",
                hold_across_edits_text(command)
            ]);
        }
        None => {}
    }
    if let Some(age) = down.heartbeat_late {
        return Ok(format!(
            "Daemon: heartbeat late: {}",
            late_heartbeat_detail(age, down.since)?
        )
        .into());
    }
    let since = match down.since {
        None => "Daemon: no daemon running".to_owned(),
        Some(t) => format!("Daemon: no daemon running since {}", iso_string(t)?),
    };
    let line = match down.starting_since {
        None => since,
        Some(_) => {
            let starting = if down.start_stopped {
                start_stopped_text(down.starting_since)?
            } else {
                "a daemon is starting".to_owned()
            };
            format!("{since}; {starting}")
        }
    };
    Ok(match &down.died {
        None => line.into(),
        Some(died) => js![line, "; it ", death_text(died), ". ", DEATH_CAUSE],
    })
}

/// `notesLines(s, command, all)`: status's own notes, then the daemon's with time and revision;
/// unless `all`, a stopped-process kind's notes fold into one line, and a daemon's exit notes of
/// one text keep only the latest, with how many there were.
fn notes_lines(
    s: &DetailView,
    command: &JsString,
    all: bool,
    collate: &dyn Collate,
) -> Result<Vec<JsString>, InvalidTime> {
    // `exits`: by text, in first-seen order, the exit notes of that text.
    let mut exits: Vec<(&JsString, Vec<&DaemonNote>)> = Vec::new();
    if !all {
        for note in s.daemon_notes.iter().filter(|n| n.exit_of.is_some()) {
            match exits.iter_mut().find(|(t, _)| **t == note.text) {
                Some((_, list)) => list.push(note),
                None => exits.push((&note.text, vec![note])),
            }
        }
    }
    let exits_of = |text: &JsString| -> Option<&Vec<&DaemonNote>> {
        exits.iter().find(|(t, _)| *t == text).map(|(_, l)| l)
    };
    let stamped = |n: &DaemonNote| -> Result<JsString, InvalidTime> {
        let at = iso_string(n.at)?;
        let text = match n.revision {
            None => js![at, ": ", n.text],
            Some(r) => js![at, ", revision ", num(r), ": ", n.text],
        };
        let same: &[&DaemonNote] = if n.exit_of.is_none() {
            &[]
        } else {
            exits_of(&n.text).map_or(&[], Vec::as_slice)
        };
        if same.len() < 2 {
            return Ok(text);
        }
        let since = iso_string(same[0].at)?;
        Ok(js![
            text,
            " (",
            same.len().to_string(),
            " notes since ",
            since,
            "; `",
            command,
            " status --notes` lists each)"
        ])
    };
    let mut groups: Vec<(&JsString, Vec<&DaemonNote>)> = Vec::new();
    let mut kept: Vec<&DaemonNote> = Vec::new();
    for note in &s.daemon_notes {
        let exit = note.exit_of.as_ref().and_then(|_| exits_of(&note.text));
        if let Some(exit) = exit
            && !std::ptr::eq(*exit.last().expect("a group holds its note"), note)
        {
            continue;
        }
        let what = if all {
            None
        } else {
            note.stopped.as_ref().map(|(what, _)| what)
        };
        match what {
            None => kept.push(note),
            Some(what) => match groups.iter_mut().find(|(w, _)| *w == what) {
                Some((_, list)) => list.push(note),
                None => groups.push((what, vec![note])),
            },
        }
    }
    let mut folded = Vec::new();
    for (what, list) in &groups {
        if let [only] = list.as_slice() {
            kept.push(only);
        } else {
            folded.push(folded_text(what, list, command, collate)?);
        }
    }
    // `sort((a, b) => a.at - b.at)`: stable; a `NaN` difference reads as equal.
    kept.sort_by(|a, b| {
        let d = a.at - b.at;
        if d < 0.0 {
            Ordering::Less
        } else if d > 0.0 {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    });
    let mut lines: Vec<JsString> = s.notes.clone();
    for note in kept {
        lines.push(stamped(note)?);
    }
    lines.extend(folded);
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = vec![JsString::from("Notes:")];
    out.extend(lines.iter().map(|note| js!["  ", note]));
    Ok(out)
}

/// `foldedText(what, list, command)`: the stopped processes of several notes, counted by command
/// line, most first, then by `localeCompare`.
fn folded_text(
    what: &JsString,
    list: &[&DaemonNote],
    command: &JsString,
    collate: &dyn Collate,
) -> Result<JsString, InvalidTime> {
    let mut counts: Vec<(JsString, f64)> = Vec::new();
    for line in list
        .iter()
        .flat_map(|n| n.stopped.iter().flat_map(|(_, c)| c))
    {
        match counts.iter_mut().find(|(l, _)| l == line) {
            Some((_, n)) => *n += 1.0,
            None => counts.push((line.clone(), 1.0)),
        }
    }
    let total = counts.iter().fold(0.0, |sum, (_, n)| sum + n);
    counts.sort_by(|a, b| {
        let d = b.1 - a.1;
        if d != 0.0 {
            return if d < 0.0 {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        collate.compare(&a.0, &b.0)
    });
    let by_command: Vec<JsString> = counts
        .iter()
        .map(|(line, n)| js![num(*n), " × ", line])
        .collect();
    // `Math.min(...ats)`: `NaN` when any is, `-0` below `+0`.
    let since = list
        .iter()
        .map(|n| n.at)
        .fold(f64::INFINITY, crate::js::js_min);
    let processes = if total == 1.0 {
        "1 process".to_owned()
    } else {
        format!("{} processes", num(total))
    };
    Ok(js![
        "stopped ",
        processes,
        " ",
        what,
        ", in ",
        plural(list.len() as f64, "note"),
        " since ",
        iso_string(since)?,
        ": ",
        crate::js::join(&by_command, "; "),
        " (`",
        command,
        " status --notes` lists each)"
    ])
}
