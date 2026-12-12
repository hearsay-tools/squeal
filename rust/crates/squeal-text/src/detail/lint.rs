//! Status's lint lines (`lintStatusPart`, `src/core/status/lint-status.ts`, with
//! `lintStatusLines` and what it calls in `src/core/lint/surface/format.ts`, spec 017 D8, D9,
//! D11). The lint store read (`lintStatusOf`) is `squeal-sections`'.

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, list, number, one_of, text, texts};
use crate::detail::code::Since;
use crate::js;
use crate::js::{js_round, num};
use crate::words::plural;

/// `LintWaitCause`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitCause {
    Ceiling,
    Share,
    Queue,
}

/// `LintCpuWait`'s fields the words read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuWait {
    pub busy: Option<f64>,
    pub limit: f64,
    pub cause: WaitCause,
}

/// `LintProgress`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub done: f64,
    pub total: f64,
    pub cpu_wait: Option<CpuWait>,
}

impl Progress {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let wait = |v: &Value, w: &str| {
            let c = Fields::of(v, w)?;
            c.req("since", number)?;
            Ok(CpuWait {
                busy: c.nullable("busy", number)?,
                limit: c.req("limit", number)?,
                cause: c.req("cause", |v, w| {
                    one_of(
                        v,
                        w,
                        &[
                            ("ceiling", WaitCause::Ceiling),
                            ("share", WaitCause::Share),
                            ("queue", WaitCause::Queue),
                        ],
                    )
                })?,
            })
        };
        Ok(Progress {
            done: f.req("done", number)?,
            total: f.req("total", number)?,
            cpu_wait: f.opt("cpuWait", wait)?,
        })
    }
}

/// `LintStatus`'s fields the lines read.
#[derive(Debug, Clone, PartialEq)]
pub struct LintStatus {
    pub off: Option<JsString>,
    pub tools_off: Option<Vec<JsString>>,
    pub failed: Option<JsString>,
    pub unreadable: Option<JsString>,
    pub failing: f64,
    pub since_registration: f64,
    pub since: Option<Since>,
    pub pending: f64,
    pub awaiting_pause: Option<f64>,
    /// `awaitingRun`: each group and its checks.
    pub awaiting_run: Option<Vec<(JsString, f64)>>,
    pub stale: f64,
    pub unknown: f64,
    /// `reasons`: each reason and its files.
    pub reasons: Vec<(JsString, f64)>,
    pub linting: Option<Progress>,
}

impl LintStatus {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let run = |v: &Value, w: &str| {
            let r = Fields::of(v, w)?;
            Ok((r.req("group", text)?, r.req("checks", number)?))
        };
        let reason = |v: &Value, w: &str| {
            let r = Fields::of(v, w)?;
            Ok((r.req("reason", text)?, r.req("files", number)?))
        };
        Ok(LintStatus {
            off: f.opt("off", text)?,
            tools_off: f.opt("toolsOff", texts)?,
            failed: f.opt("failed", text)?,
            unreadable: f.opt("unreadable", text)?,
            failing: f.req("failing", number)?,
            since_registration: f.req("sinceRegistration", number)?,
            since: f.nullable("since", Since::decode)?,
            pending: f.req("pending", number)?,
            awaiting_pause: f.opt("awaitingPause", number)?,
            awaiting_run: f.opt("awaitingRun", |v, w| list(v, w, run))?,
            stale: f.req("stale", number)?,
            unknown: f.req("unknown", number)?,
            reasons: f.req("reasons", |v, w| list(v, w, reason))?,
            linting: f.opt("linting", Progress::decode)?,
        })
    }
}

/// Whether a code unit is JavaScript whitespace (every one is in the BMP).
fn space(u: u16) -> bool {
    char::from_u32(u32::from(u)).is_some_and(squeal_keys::js::is_js_whitespace)
}

/// `lineOf(text)`: `text.split("\n")[0].trim()`.
fn line_of(text: &JsString) -> JsString {
    let units: Vec<u16> = text.units().collect();
    let first = units
        .iter()
        .position(|u| *u == u16::from(b'\n'))
        .map_or(&units[..], |end| &units[..end]);
    let start = first.iter().position(|u| !space(*u)).unwrap_or(first.len());
    let end = first
        .iter()
        .rposition(|u| !space(*u))
        .map_or(start, |i| i + 1);
    JsString::from_utf16(first[start..end].to_vec())
}

/// `firstLine(text)`: `lineOf(text).replace(/\.$/, "")`, one final full stop off.
fn first_line(text: &JsString) -> JsString {
    let line = line_of(text);
    let len = line.len_utf16();
    if line.units().last() == Some(u16::from(b'.')) {
        line.slice(0, len - 1)
    } else {
        line
    }
}

/// `lintOffLine(reason)`.
fn lint_off_line(reason: &JsString) -> JsString {
    js!["Lint: off: ", first_line(reason), "."]
}

/// `lintFailedLine(reason)`.
fn lint_failed_line(reason: &JsString) -> JsString {
    js!["Lint: unknown: ", first_line(reason), "."]
}

/// `cpuWaitWords(wait)`.
fn cpu_wait_words(wait: CpuWait) -> String {
    match wait.cause {
        WaitCause::Share => "waiting for this worktree's share of the worker pool".to_owned(),
        WaitCause::Queue => "waiting in line for a free worker of the pool".to_owned(),
        WaitCause::Ceiling => {
            let busy = wait
                .busy
                .map_or(String::new(), |b| format!("{} busy, ", num(js_round(b))));
            format!(
                "waiting for CPU ({busy}limit {})",
                num(js_round(wait.limit * 100.0) / 100.0)
            )
        }
    }
}

/// `lintingWords(progress)`.
fn linting_words(p: Progress) -> String {
    let head = if p.total == 0.0 {
        "linting has not started".to_owned()
    } else {
        format!("linting, {} of {}", num(p.done), plural(p.total, "file"))
    };
    match p.cpu_wait {
        None => head,
        Some(wait) => format!("{head}; {}", cpu_wait_words(wait)),
    }
}

/// `lintStatusPart(s, command)`: `lintStatusLines` while lint is on.
pub fn lint_status_part(lint: Option<&LintStatus>, command: &JsString) -> Vec<JsString> {
    lint.map(|l| lint_status_lines(l, command))
        .unwrap_or_default()
}

/// `lintStatusLines(status, command)`: `Lint: 12 files with findings, 2 since this session
/// started, 40 stale; squeal lint lists them.`, then the unknown files by reason and D9's.
pub fn lint_status_lines(status: &LintStatus, command: &JsString) -> Vec<JsString> {
    let tools_off: Vec<JsString> = status
        .tools_off
        .iter()
        .flatten()
        .map(lint_off_line)
        .collect();
    if let Some(off) = &status.off {
        return std::iter::once(lint_off_line(off))
            .chain(tools_off)
            .collect();
    }
    if let Some(unreadable) = &status.unreadable {
        return vec![js![
            "Lint: unknown: the lint store cannot be read: ",
            first_line(unreadable),
            "."
        ]];
    }
    let linting = status
        .linting
        .map_or(String::new(), |p| format!("; {}", linting_words(p)));
    let counted = status.linting.is_none() || status.failing > 0.0 || status.stale > 0.0;
    let awaiting = status.awaiting_pause.unwrap_or(0.0);
    let runs = status.awaiting_run.clone().unwrap_or_default();
    let not_linted = status.pending - awaiting - runs.iter().fold(0.0, |sum, (_, n)| sum + n);
    let mut parts: Vec<JsString> =
        vec![format!("{} with findings", plural(status.failing, "file")).into()];
    if let Some(since) = status.since {
        parts.push(format!("{} {}", num(status.since_registration), since.words()).into());
    }
    if status.stale != 0.0 {
        parts.push(format!("{} stale", num(status.stale)).into());
    }
    // `notLinted <= 0` is false for `NaN`, which is then listed.
    if not_linted > 0.0 || not_linted.is_nan() {
        parts.push(format!("{} not linted yet", num(not_linted)).into());
    }
    if awaiting != 0.0 {
        let verb = if awaiting == 1.0 { "waits" } else { "wait" };
        parts.push(format!("{} {verb} for the agent to pause", num(awaiting)).into());
    }
    for (group, checks) in &runs {
        let verb = if *checks == 1.0 { "waits" } else { "wait" };
        parts.push(js![
            num(*checks),
            " ",
            verb,
            " for ",
            command,
            " run ",
            group
        ]);
    }
    if status.unknown != 0.0 {
        parts.push(format!("{} unknown", num(status.unknown)).into());
    }
    let head = if counted {
        js![
            "Lint: ",
            crate::js::join(&parts, ", "),
            linting,
            "; ",
            command,
            " lint lists them."
        ]
    } else {
        let p = status.linting.unwrap_or(Progress {
            done: 0.0,
            total: 0.0,
            cpu_wait: None,
        });
        format!("Lint: {}.", linting_words(p)).into()
    };
    let mut out = vec![head];
    out.extend(status.reasons.iter().map(|(reason, files)| {
        js![
            "Lint: unknown: ",
            plural(*files, "file"),
            ": ",
            first_line(reason),
            "."
        ]
    }));
    if let Some(failed) = &status.failed {
        out.push(lint_failed_line(failed));
    }
    out.extend(tools_off);
    out
}
