//! A report as `JSON.stringify(report, null, 2)` writes it: the keys in `readCodeReport`'s order
//! (`src/cli/code-report.ts`), optional ones absent rather than `null` where TypeScript spreads
//! them in.

use squeal_json::{Object, Value};

use crate::coverage::CoverageReport;
use crate::report::{CodeReport, FileReason, ReportFile, ReportFunction};
use crate::since::{SinceScope, ToldScope};
use crate::store::CodeCheck;

fn opt(x: Option<f64>) -> Value {
    x.map_or(Value::Null, Value::from)
}

fn check_into(o: &mut Object, check: &CodeCheck) {
    o.insert("path", check.path.as_str());
    o.insert("qualifiedName", check.qualified_name.as_str());
    o.insert("occurrence", check.occurrence);
}

fn function(f: &ReportFunction) -> Value {
    let mut o = Object::new();
    check_into(&mut o, &f.check);
    o.insert("line", f.line.clone());
    o.insert("outcome", f.outcome.as_str());
    o.insert("complexity", opt(f.complexity));
    o.insert("threshold", opt(f.threshold));
    o.insert("decisions", f.decisions.clone());
    o.insert("changedAt", f.changed_at);
    if let Some(c) = &f.coverage {
        o.insert("coverage", c.clone());
    }
    Value::Object(o)
}

fn file(f: &ReportFile) -> Value {
    let mut o = Object::new();
    o.insert("path", f.path.as_str());
    let reason = match f.reason {
        FileReason::Pending { .. } => "pending",
        FileReason::TooBig => "too-big",
        FileReason::ParseError { .. } => "parse-error",
        FileReason::NotCounted => "not-counted",
        FileReason::CouldNotCount { .. } => "could-not-count",
    };
    o.insert("reason", reason);
    o.insert("size", f.size);
    match &f.reason {
        FileReason::Pending { revision } => o.insert("revision", *revision),
        FileReason::ParseError { unknown } => o.insert("unknown", *unknown),
        FileReason::CouldNotCount { error: Some(error) } => o.insert("error", error.clone()),
        _ => {}
    }
    Value::Object(o)
}

fn coverage(c: &CoverageReport) -> Value {
    let mut o = Object::new();
    o.insert("threshold", opt(c.threshold));
    let functions = c.functions.iter().map(|f| {
        let mut o = Object::new();
        check_into(&mut o, &f.check);
        o.insert("measure", f.measure.as_str());
        o.insert("outcome", f.outcome.as_str());
        o.insert("value", opt(f.value));
        o.insert("changedAt", f.changed_at);
        Value::Object(o)
    });
    o.insert("functions", Value::Array(functions.collect()));
    o.insert("uncovered", c.uncovered);
    o.insert("notJudged", c.not_judged);
    if let Some((files, runners)) = &c.not_measured {
        o.insert(
            "notMeasured",
            squeal_json::object! { "files" => *files, "runners" => Value::Array(runners.clone()) },
        );
    }
    if let Some(n) = c.not_loaded {
        o.insert("notLoaded", n);
    }
    if let Some(checks) = &c.checks {
        o.insert("checks", checks.clone());
    }
    if c.children {
        o.insert("children", true);
    }
    Value::Object(o)
}

/// The report as a JSON value.
pub fn report_json(r: &CodeReport) -> Value {
    let mut o = Object::new();
    o.insert("v", 1i64);
    o.insert("available", true);
    o.insert("threshold", r.threshold);
    o.insert("maxFileBytes", r.max_file_bytes);
    o.insert("paths", r.paths.as_ref());
    if let Some(since) = &r.changed_since {
        let value = since.as_ref().map_or(Value::Null, |s| {
            let scope = match s.scope {
                SinceScope::Session => "session",
                SinceScope::Oldest => "oldest",
            };
            squeal_json::object! { "revision" => s.bound.since, "scope" => scope }
        });
        o.insert("changedSince", value);
    }
    if let Some(told) = &r.told {
        let value = told.map_or(Value::Null, |scope| {
            let scope = match scope {
                ToldScope::Session => "session",
                ToldScope::Worktree => "worktree",
            };
            squeal_json::object! { "scope" => scope }
        });
        o.insert("told", value);
    }
    o.insert(
        "functions",
        Value::Array(r.functions.iter().map(function).collect()),
    );
    o.insert("files", Value::Array(r.files.iter().map(file).collect()));
    if let Some(c) = &r.coverage {
        o.insert("coverage", coverage(c));
    }
    Value::Object(o)
}
