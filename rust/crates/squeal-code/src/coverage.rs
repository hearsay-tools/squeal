//! The coverage part of a pathless report (`coverageReport` and `coveragePart` in
//! `src/cli/code-coverage.ts`, `code-report.ts`), read while the coverage step has written its
//! summary, code meta `coverage:<worktree>`.

use std::collections::HashSet;

use squeal_json::{Object, Value};
use squeal_store::StoreError;

use crate::collate::Collation;
use crate::since::{CodeSince, ToldTo, is_own};
use crate::store::{CodeCheck, CodeReads, CodeState, Measure, Outcome};
use crate::told::told_over;
use crate::words::runner_name;

/// One function the coverage part lists.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverageFunction {
    pub check: CodeCheck,
    pub measure: Measure,
    pub outcome: Outcome,
    pub value: Option<f64>,
    pub changed_at: i64,
}

/// `CodeReportCoverage`.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverageReport {
    pub threshold: Option<f64>,
    pub functions: Vec<CoverageFunction>,
    pub uncovered: i64,
    pub not_judged: i64,
    /// The files not measured and the runners that give them no record.
    pub not_measured: Option<(i64, Vec<Value>)>,
    pub not_loaded: Option<i64>,
    /// The summary's `checks`, as stored.
    pub checks: Option<Value>,
    pub children: bool,
}

const MEASURES: [Measure; 2] = [Measure::Crap, Measure::Uncovered];

/// `readSummary`: `{ v: 1, since: number, files: object, ... }`; `None` before the first step.
/// The one reader of the summary: `squeal code` and the `code` block of `status` both read it.
pub fn read_summary(
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
) -> Result<Option<Object>, StoreError> {
    let Some(text) = code.meta(&format!("coverage:{worktree_id}"))? else {
        return Ok(None);
    };
    let Ok(Value::Object(summary)) = squeal_json::parse(&text) else {
        return Ok(None);
    };
    let is_number = |v: &Value| matches!(v, Value::Int(_) | Value::Real(_));
    let valid = summary
        .get("v")
        .is_some_and(|v| matches!(v, Value::Int(1)) || *v == Value::Real(1.0))
        && summary.get("since").is_some_and(is_number)
        && summary.get("files").and_then(Value::as_object).is_some();
    Ok(valid.then_some(summary))
}

/// `coveragePart`: with `--told` and no failing coverage state told in full, none.
pub fn coverage_part(
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
    states: &[CodeState],
    since: Option<&Option<CodeSince>>,
    to: Option<&Option<ToldTo>>,
    collation: &Collation,
) -> Result<Option<CoverageReport>, StoreError> {
    let told = match to {
        None => None,
        Some(None) => Some(Vec::new()),
        Some(Some(to)) => Some(told_over(code, states, &to.consumers, &MEASURES)?),
    };
    if told.as_ref().is_some_and(Vec::is_empty) {
        return Ok(None);
    }
    coverage_report(code, worktree_id, states, since, told, collation)
}

/// `notMeasuredBy`: the runner names of an `unknown` file with `runners`; a non-array throws.
fn not_measured_by(file: Option<&Value>) -> Result<Option<Vec<Value>>, StoreError> {
    let Some(file) = file else { return Ok(None) };
    if file.get("state").and_then(Value::as_str) != Some("unknown") {
        return Ok(None);
    }
    match file.get("runners") {
        None => Ok(None),
        Some(Value::Array(runners)) => Ok(Some(runners.iter().map(runner_name).collect())),
        Some(_) => Err(StoreError::Decode {
            store: "code.sqlite".into(),
            column: "meta".into(),
            reason: "a coverage file's runners is no array".into(),
        }),
    }
}

/// `notLoaded`: no test file Squeal runs loads it.
fn not_loaded(file: Option<&Value>) -> bool {
    file.is_some_and(|f| {
        f.get("state").and_then(Value::as_str) == Some("unknown")
            && f.get("cause").and_then(Value::as_str) == Some("no-loader")
    })
}

/// `coverageReport(code, worktreeId, keep, since, told)` with every path kept.
fn coverage_report(
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
    all: &[CodeState],
    since: Option<&Option<CodeSince>>,
    told: Option<Vec<CodeState>>,
    collation: &Collation,
) -> Result<Option<CoverageReport>, StoreError> {
    let Some(summary) = read_summary(code, worktree_id)? else {
        return Ok(None);
    };
    let told_given = told.is_some();
    let states: Vec<CodeState> = told.unwrap_or_else(|| {
        MEASURES
            .iter()
            .flat_map(|&m| all.iter().filter(move |s| s.measure == m))
            .cloned()
            .collect()
    });
    let mut functions = Vec::new();
    for s in &states {
        let changed = if told_given {
            true
        } else {
            match since {
                None => s.measure == Measure::Crap && s.outcome == Outcome::Fail,
                Some(None) => false,
                Some(Some(since)) => code
                    .last_transition(worktree_id, &s.check, s.measure)?
                    .is_some_and(|t| is_own(&since.bound, t.revision as f64)),
            }
        };
        if changed {
            functions.push(CoverageFunction {
                check: s.check.clone(),
                measure: s.measure,
                outcome: s.outcome,
                value: s.value,
                changed_at: s.changed_at,
            });
        }
    }
    functions.sort_by(|a, b| {
        b.changed_at
            .cmp(&a.changed_at)
            .then_with(|| collation.compare(&a.check.path, &b.check.path))
    });
    let threshold = states
        .iter()
        .find(|s| s.measure == Measure::Crap && s.threshold.is_some())
        .and_then(|s| s.threshold);
    let files = summary
        .get("files")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let file = |path: &str| files.get(path);
    let waiting: Vec<String> = files
        .iter()
        .map(|(path, _)| path.to_string_lossy().into_owned())
        .filter(|path| {
            file(path)
                .and_then(|f| f.get("state"))
                .and_then(Value::as_str)
                != Some("judged")
        })
        .collect();
    let proved: HashSet<&str> = states
        .iter()
        .filter(|s| matches!(s.outcome, Outcome::Pass | Outcome::Fail))
        .map(|s| s.check.path.as_str())
        .collect();
    let mut runners: Vec<Value> = Vec::new();
    let mut not_measured = 0;
    for path in &waiting {
        if proved.contains(path.as_str()) {
            continue;
        }
        if let Some(names) = not_measured_by(file(path))? {
            not_measured += 1;
            for name in names {
                if !runners.contains(&name) {
                    runners.push(name);
                }
            }
        }
    }
    runners
        .sort_by(|a, b| crate::utf16_cmp(&crate::words::js_string(a), &crate::words::js_string(b)));
    let loaderless: Vec<&str> = waiting
        .iter()
        .filter(|path| !proved.contains(path.as_str()) && not_loaded(file(path)))
        .map(String::as_str)
        .collect();
    let unloaded = all
        .iter()
        .filter(|s| s.measure == Measure::Complexity && loaderless.contains(&s.check.path.as_str()))
        .map(|s| s.check.path.as_str())
        .collect::<HashSet<_>>()
        .len() as i64;
    Ok(Some(CoverageReport {
        threshold,
        uncovered: states
            .iter()
            .filter(|s| s.measure == Measure::Uncovered && s.outcome == Outcome::Fail)
            .count() as i64,
        not_judged: waiting.len() as i64 - not_measured - loaderless.len() as i64,
        not_measured: (not_measured > 0).then_some((not_measured, runners)),
        not_loaded: (unloaded > 0).then_some(unloaded),
        checks: summary.get("checks").cloned(),
        children: summary.get("children") == Some(&Value::Bool(true)),
        functions,
    }))
}
