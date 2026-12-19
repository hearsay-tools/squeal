//! `formatCodeReport` (`src/cli/code.ts`) and `coverageLines`
//! (`src/cli/code-coverage.ts`).

use std::cmp::Ordering;

use squeal_json::Value;

use crate::coverage::CoverageReport;
use crate::report::{CodeReport, FileReason, ReportFile};
use crate::since::{SinceScope, ToldScope};
use crate::store::{Measure, Outcome};
use crate::words::{
    function_name, js_round, js_string, measured, no_coverage_words, num, plural, tested,
    to_fixed_1, told_over_words, untested,
};

/// `decisionsText`: `if 12, logical 6`, most first, a tie by kind in collation order.
fn decisions_text(decisions: &Value, compare: &dyn Fn(&str, &str) -> Ordering) -> String {
    let Some(object) = decisions.as_object() else {
        return String::new();
    };
    let count = |v: &Value| match v {
        Value::Int(n) => *n as f64,
        Value::Real(x) => *x,
        _ => f64::NAN,
    };
    let mut entries: Vec<(String, &Value)> = object
        .iter()
        .map(|(k, v)| (k.to_string_lossy().into_owned(), v))
        .collect();
    entries.sort_by(|(a, x), (b, y)| {
        let d = count(y) - count(x);
        if d != 0.0 && !d.is_nan() {
            return if d < 0.0 {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        compare(a, b)
    });
    entries
        .iter()
        .map(|(kind, n)| format!("{kind} {}", js_string(n)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `kib`: `512 KiB`.
fn kib(bytes: f64) -> String {
    format!("{} KiB", num(js_round(bytes / 1024.0)))
}

fn file_line(f: &ReportFile, limit: f64) -> String {
    let path = &f.path;
    match &f.reason {
        FileReason::Pending { revision } => {
            format!("  {path}: pending: changed since revision {revision}, not counted yet")
        }
        FileReason::TooBig => format!(
            "  {path}: {}, over the {} limit (complexity.maxFileBytes); its functions are not counted",
            kib(f.size as f64),
            kib(limit)
        ),
        FileReason::ParseError { unknown } => format!(
            "  {path}: does not parse; {} in its errors not judged",
            plural(*unknown, "function")
        ),
        FileReason::NotCounted => format!("  {path}: not counted yet"),
        FileReason::CouldNotCount { error } => format!(
            "  {path}: unknown: could not count ({})",
            error.as_ref().map_or("undefined".to_owned(), js_string)
        ),
    }
}

/// `toldWho`.
fn told_who(r: &CodeReport) -> &'static str {
    if matches!(r.told, Some(Some(ToldScope::Worktree))) {
        "a session in this worktree was"
    } else {
        "this session was"
    }
}

/// `whatListed`.
fn what_listed(r: &CodeReport) -> String {
    let threshold = num(r.threshold);
    if let Some(paths) = &r.paths {
        let list = paths.join(", ");
        return format!(
            "in {}, threshold {threshold}",
            if list.is_empty() { "." } else { &list }
        );
    }
    if r.changed_since.is_some() {
        "changed".to_owned()
    } else if r.told.is_none() {
        format!("over {threshold}")
    } else {
        format!("over {threshold} that {} told about", told_who(r))
    }
}

/// `scopeLines`.
fn scope_lines(r: &CodeReport) -> Vec<String> {
    match (&r.changed_since, &r.told) {
        (Some(None), _) => {
            vec!["No session is registered in this worktree, so nothing changed since one started.".into()]
        }
        (Some(Some(since)), _) => vec![format!(
            "Changed since revision {}, {}.",
            num(since.bound.since),
            match since.scope {
                SinceScope::Session => "when this session registered",
                SinceScope::Oldest => "the oldest registration in this worktree",
            }
        )],
        (None, Some(None)) => vec!["No session is registered in this worktree, so none was told.".into()],
        (None, Some(Some(ToldScope::Worktree))) => vec![
            "This shell's session is not registered here, so these are told to any session that is.".into(),
        ],
        _ => Vec::new(),
    }
}

/// `formatCodeReport(report)`.
pub fn format_code_report(r: &CodeReport, compare: &dyn Fn(&str, &str) -> Ordering) -> String {
    let mut lines = vec![format!(
        "Complexity: {} {}",
        plural(r.functions.len() as i64, "function"),
        what_listed(r)
    )];
    lines.extend(scope_lines(r));
    for f in &r.functions {
        let path = &f.check.path;
        let place = if f.line.is_null() {
            path.clone()
        } else {
            format!("{path}:{}", js_string(&f.line))
        };
        let decisions = decisions_text(&f.decisions, compare);
        let cc = match f.complexity {
            None => "not counted".to_owned(),
            Some(c) if decisions.is_empty() => format!("CC {}", num(c)),
            Some(c) => format!("CC {} ({decisions})", num(c)),
        };
        let state = match f.outcome {
            Outcome::Fail => format!("over since revision {}", f.changed_at.unwrap_or_default()),
            Outcome::Pass => "at or under".to_owned(),
            other => other.as_str().to_owned(),
        };
        lines.push(format!(
            "  {place}  {}  {cc}, {state}{}",
            function_name(&f.check),
            crate::named::words(f.coverage.as_ref())
        ));
    }
    let who = r.told.is_some().then(|| told_who(r));
    lines.extend(coverage_lines(
        r.coverage.as_ref(),
        r.changed_since.is_some(),
        "squeal",
        who,
    ));
    if !r.files.is_empty() {
        lines.push("Not judged:".to_owned());
        lines.extend(r.files.iter().map(|f| file_line(f, r.max_file_bytes)));
    }
    format!("{}\n", lines.join("\n"))
}

/// `score`: `not judged`, an integer as is, else one decimal.
pub(super) fn score(value: Option<f64>) -> String {
    match value {
        None => "not judged".to_owned(),
        Some(x) if x.is_finite() && x.fract() == 0.0 => num(x),
        Some(x) => to_fixed_1(x),
    }
}

/// The summary's `checks`, or both when it has none: `(any is on, crap is, uncovered is)`.
fn checks_on(c: &CoverageReport) -> (bool, bool, bool) {
    let Some(Value::Array(checks)) = &c.checks else {
        return (true, true, true);
    };
    let has = |name: &str| checks.iter().any(|v| v.as_str() == Some(name));
    (!checks.is_empty(), has("crap"), has("uncovered"))
}

/// `allHead`.
fn all_head(c: &CoverageReport, command: &str) -> String {
    let (any, crap, uncovered) = checks_on(c);
    if !any {
        return "Coverage: no check is on: crap.enabled and coverage.untested are false".to_owned();
    }
    let mut parts = Vec::new();
    if crap {
        let threshold = c.threshold.map_or("the threshold".to_owned(), num);
        parts.push(format!(
            "{} over {threshold}",
            plural(c.functions.len() as i64, "function")
        ));
    }
    if uncovered {
        parts.push(format!("{} untested", plural(c.uncovered, "function")));
    }
    let label = if crap { "CRAP" } else { "Coverage" };
    format!(
        "{label}: {}; {command} code <path> shows them by file",
        parts.join("; ")
    )
}

/// `toldHead`.
fn told_head(c: &CoverageReport, who: &str) -> String {
    let crap = c
        .functions
        .iter()
        .filter(|f| f.measure == Measure::Crap)
        .count() as i64;
    let mut parts = Vec::new();
    if crap != 0 {
        parts.push((
            crap,
            format!("over CRAP {}", num(c.threshold.unwrap_or(0.0))),
        ));
    }
    if c.uncovered != 0 {
        parts.push((c.uncovered, "untested".to_owned()));
    }
    format!(
        "Coverage: {} that {who} told about",
        told_over_words(&parts)
    )
}

/// `coverageLines(c, changed, command, told)`.
pub fn coverage_lines(
    c: Option<&CoverageReport>,
    changed: bool,
    command: &str,
    told: Option<&str>,
) -> Vec<String> {
    let Some(c) = c else { return Vec::new() };
    let head = match told {
        Some(who) => told_head(c, who),
        None if changed => format!(
            "Coverage: {} since the registration",
            plural(c.functions.len() as i64, "change")
        ),
        None => all_head(c, command),
    };
    let mut lines = vec![head];
    for f in &c.functions {
        let what = match (f.measure, f.outcome) {
            (Measure::Crap, outcome) => format!("CRAP {}, {}", score(f.value), outcome.as_str()),
            (_, Outcome::Fail) => untested(c.children),
            _ => tested(c.children).to_owned(),
        };
        lines.push(format!(
            "  {}  {}  {what}, since revision {}",
            f.check.path,
            function_name(&f.check),
            f.changed_at
        ));
    }
    if c.uncovered > 0 || c.functions.iter().any(|f| f.outcome == Outcome::Fail) {
        lines.push(measured(c.children));
    }
    if c.not_judged != 0 {
        lines.push(format!(
            "  {} not judged yet keep their last states",
            plural(c.not_judged, "file")
        ));
    }
    if let Some((files, runners)) = &c.not_measured {
        lines.push(format!(
            "  {} not measured: {}",
            plural(*files, "file"),
            no_coverage_words(runners)
        ));
    }
    if let Some(n) = c.not_loaded {
        lines.push(format!(
            "  {} not measured: no test Squeal runs loads them",
            plural(n, "file")
        ));
    }
    lines
}
