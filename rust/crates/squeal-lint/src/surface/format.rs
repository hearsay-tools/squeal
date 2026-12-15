//! The exact human wording of `surface/format.ts`.
use super::*;
use squeal_json::{JsString, number};
use squeal_keys::js::js_trim;
use std::fmt::Write;

pub const LINT_STALE: &str =
    "an input changed since it was linted; linting resumes when the agent is idle";
fn line(text: &str) -> &str {
    js_trim(text.split('\n').next().unwrap_or_default())
}
fn first(text: &str) -> &str {
    let s = line(text);
    s.strip_suffix('.').unwrap_or(s)
}
fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}
fn stale(n: usize) -> String {
    if n == 0 {
        String::new()
    } else {
        format!(", {n} stale")
    }
}
// Group by the original UTF-16 label. Two distinct labels may display identically.
fn message_line(message: &JsString) -> JsString {
    map_bmp(message, |s| line(s).to_owned())
}
fn by_rule(out: &mut String, sign: char, findings: &[LintFinding]) {
    let mut named: Vec<(JsString, usize)> = vec![];
    let mut rest = 0;
    for f in findings {
        let rule = f.rule.clone().unwrap_or_else(|| message_line(&f.message));
        if let Some((_, n)) = named.iter_mut().find(|(r, _)| *r == rule) {
            *n += 1;
        } else if named.len() < 3 {
            named.push((rule, 1));
        } else {
            rest += 1;
        }
    }
    for (r, n) in named {
        write!(out, ", {sign}{n} {r}").unwrap();
    }
    if rest != 0 {
        write!(out, ", {sign}{rest} more").unwrap();
    }
}
pub fn lint_subject(check: &LintCheckId) -> String {
    match check.tool {
        LintTool::Eslint => check.path.clone(),
        LintTool::Oxlint => format!("{} (oxlint)", check.path),
    }
}
pub fn lint_entry_line(entry: &LintNewsEntry) -> String {
    let subject = lint_subject(&entry.check);
    let LintChange {
        kind,
        added,
        removed,
    } = &entry.change;
    match kind {
        LintChangeKind::Removed => {
            return format!("RESOLVED lint: {subject}: deleted or no longer linted");
        }
        LintChangeKind::FailToPass => return format!("PASS lint: {subject}: no findings"),
        _ => {}
    }
    let count = entry
        .findings
        .map_or_else(|| "findings not stored".into(), |n| plural(n, "finding"));
    let mut out = format!("FAIL lint: {subject}: {count}");
    if entry.stale {
        write!(out, " ({LINT_STALE})").unwrap();
    }
    by_rule(&mut out, '+', added);
    by_rule(&mut out, '-', removed);
    if let [only] = added.as_slice()
        && only.rule.is_some()
        && removed.is_empty()
    {
        write!(out, " ({})", line(&only.message.to_string_lossy())).unwrap();
    }
    out
}
pub fn lint_summary_line(s: &LintSummary, command: &str) -> String {
    let (what, when) = match s.reason {
        SummaryReason::First => ("Lint", ""),
        SummaryReason::Config => ("Lint config changed", " now"),
    };
    format!(
        "{what}: {} with findings{when}{}; {command} lint lists them.",
        plural(s.failing, "file"),
        stale(s.stale)
    )
}
pub fn lint_failed_line(s: &str) -> String {
    format!("Lint: unknown: {}.", first(s))
}
pub fn lint_off_line(s: &str) -> String {
    format!("Lint: off: {}.", first(s))
}
fn unreadable(s: &str) -> String {
    format!(
        "Lint: unknown: the lint store cannot be read: {}.",
        first(s)
    )
}
pub fn lint_lines(news: &LintNews, command: &str) -> Vec<String> {
    let mut out = vec![];
    if let Some(s) = &news.summary {
        out.push(lint_summary_line(s, command));
    }
    out.extend(news.entries.iter().map(lint_entry_line));
    if news.more > 0 {
        out.push(format!(
            "and {} more lint change{}; {command} lint --changed lists them.",
            news.more,
            if news.more == 1 { "" } else { "s" }
        ));
    }
    if let Some(s) = &news.failed {
        out.push(lint_failed_line(s));
    }
    if let Some(s) = &news.off {
        out.push(lint_off_line(s));
    }
    out
}
pub fn lint_changes(n: &LintNews) -> usize {
    n.entries.len() + n.more
}
pub fn lint_title_words(news: &LintNews) -> Option<String> {
    let n = lint_changes(news);
    (n > 0).then(|| plural(n, "lint change"))
}
fn round(x: f64) -> f64 {
    let base = x.floor();
    if x - base >= 0.5 { base + 1.0 } else { base }
}
pub fn cpu_wait_words(w: &LintCpuWait) -> String {
    match w.cause {
        LintWaitCause::Share => "waiting for this worktree's share of the worker pool".into(),
        LintWaitCause::Queue => "waiting in line for a free worker of the pool".into(),
        LintWaitCause::Ceiling => {
            let busy = w
                .busy
                .map(|x| format!("{} busy, ", number(round(x))))
                .unwrap_or_default();
            format!(
                "waiting for CPU ({busy}limit {})",
                number(round(w.limit * 100.) / 100.)
            )
        }
    }
}
fn linting_words(p: &LintProgress) -> String {
    let mut out = if p.total == 0 {
        "linting has not started".into()
    } else {
        format!("linting, {} of {}", p.done, plural(p.total, "file"))
    };
    if let Some(w) = &p.cpu_wait {
        write!(out, "; {}", cpu_wait_words(w)).unwrap();
    }
    out
}
pub fn lint_registration_line(reg: &LintRegistration, command: &str) -> String {
    let r = &reg.reasons;
    if let Some(s) = &r.off {
        return lint_off_line(s);
    }
    if let Some(s) = &r.unreadable {
        return unreadable(s);
    }
    if let Some(s) = &r.failed {
        return lint_failed_line(s);
    }
    if let Some(p) = &reg.linting {
        return format!("Lint: {}.", linting_words(p));
    }
    format!(
        "Lint: {} with findings{}; {command} lint lists them.",
        plural(reg.failing, "file"),
        stale(reg.stale)
    )
}
fn status_line(s: &LintStatus, command: &str) -> String {
    let c = &s.counts;
    if let Some(p) = &s.linting
        && c.failing == 0
        && c.stale == 0
    {
        return format!("Lint: {}.", linting_words(p));
    }
    let mut out = format!("Lint: {} with findings", plural(c.failing, "file"));
    if let Some(scope) = s.since {
        let which = match scope {
            Since::Session => "this",
            Since::Oldest => "the oldest registered",
        };
        write!(
            out,
            ", {} since {which} session started",
            s.since_registration
        )
        .unwrap();
    }
    out.push_str(&stale(c.stale));
    let held = s.awaiting_pause + s.awaiting_run.iter().map(|(_, n)| n).sum::<usize>();
    if c.pending > held {
        write!(out, ", {} not linted yet", c.pending - held).unwrap();
    }
    let waits = |n: usize| if n == 1 { "waits" } else { "wait" };
    if s.awaiting_pause > 0 {
        write!(
            out,
            ", {} {} for the agent to pause",
            s.awaiting_pause,
            waits(s.awaiting_pause)
        )
        .unwrap();
    }
    for (g, n) in &s.awaiting_run {
        write!(out, ", {n} {} for {command} run {g}", waits(*n)).unwrap();
    }
    if c.unknown > 0 {
        write!(out, ", {} unknown", c.unknown).unwrap();
    }
    if let Some(p) = &s.linting {
        write!(out, "; {}", linting_words(p)).unwrap();
    }
    format!("{out}; {command} lint lists them.")
}
pub fn lint_status_lines(s: &LintStatus, command: &str) -> Vec<String> {
    let mut out = vec![];
    if let Some(off) = &s.reasons.off {
        out.push(lint_off_line(off));
    } else if let Some(reason) = &s.reasons.unreadable {
        return vec![unreadable(reason)];
    } else {
        out.push(status_line(s, command));
        for (r, n) in &s.counts.reasons {
            out.push(format!(
                "Lint: unknown: {}: {}.",
                plural(*n, "file"),
                first(r)
            ));
        }
        if let Some(failed) = &s.reasons.failed {
            out.push(lint_failed_line(failed));
        }
    }
    out.extend(s.reasons.tools_off.iter().map(|s| lint_off_line(s)));
    out
}
