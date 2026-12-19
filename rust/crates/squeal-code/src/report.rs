//! `readCodeReport` (`src/cli/code-report.ts`): every function over the threshold,
//! newest first by the revision it went over; with `--changed` those whose state changed since
//! the registration `code_since` names, with `--told` those the consumers `told_to` names were
//! told of in full; the files not judged; the coverage part.

use std::collections::{HashMap, HashSet};

use squeal_json::Value;
use squeal_policy::ComplexityPolicy;
use squeal_store::repos::ShellSession;
use squeal_store::{Snapshot, StoreError};

use crate::collate::Collation;
use crate::coverage::{CoverageReport, coverage_part};
use crate::since::{CodeSince, ToldTo, code_seen_up_to, code_since, is_own, told_to};
use crate::store::{CodeCheck, CodeFile, CodeReads, CodeState, Measure, Outcome};
use crate::told::{changed_not_judged, read_uncountable, told_over, uncountable_files};

/// One function the report lists.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportFunction {
    pub check: CodeCheck,
    /// Its first line in the current count: the stored `range.startLine`, `Null` when the file's
    /// count is not stored or holds none.
    pub line: Value,
    pub outcome: Outcome,
    pub complexity: Option<f64>,
    pub threshold: Option<f64>,
    /// Decision points by kind, as the count stores them.
    pub decisions: Value,
    pub changed_at: Option<i64>,
    pub coverage: Option<Value>,
}

/// Why a file's functions are not judged.
#[derive(Debug, Clone, PartialEq)]
pub enum FileReason {
    Pending {
        revision: i64,
    },
    TooBig,
    /// The functions in an error's range, `unknown`.
    ParseError {
        unknown: i64,
    },
    NotCounted,
    /// The counter's last error, as stored; `None` when the record holds none.
    CouldNotCount {
        error: Option<Value>,
    },
}

/// A file not judged.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportFile {
    pub path: String,
    pub size: i64,
    pub reason: FileReason,
}

/// `squeal code --json`.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeReport {
    pub paths: Option<Vec<String>>,
    pub threshold: f64,
    pub max_file_bytes: f64,
    /// With `--changed`: the registration changes count from, `None` inside when none is.
    pub changed_since: Option<Option<CodeSince>>,
    /// With `--told`: whose views it read, `None` inside when no consumer is registered.
    pub told: Option<Option<crate::since::ToldScope>>,
    pub functions: Vec<ReportFunction>,
    pub files: Vec<ReportFile>,
    pub coverage: Option<CoverageReport>,
}

/// What one report asks for.
pub struct ReportOptions<'a> {
    pub changed: bool,
    pub told: bool,
    pub shell: &'a ShellSession,
    pub collation: &'a Collation,
}

/// `JSON.stringify([path, qualifiedName, occurrence])` of a stored count's function.
fn count_key(path: &str, function: &Value) -> String {
    let field = |name: &str| function.get(name).cloned().unwrap_or(Value::Null);
    let key = Value::Array(vec![
        Value::from(path),
        field("qualifiedName"),
        field("occurrence"),
    ]);
    squeal_json::to_string(&key)
}

fn check_key(check: &CodeCheck) -> String {
    count_key(
        &check.path,
        &squeal_json::object! { "qualifiedName" => check.qualified_name.as_str(), "occurrence" => check.occurrence },
    )
}

/// The counted functions of each file, by `count_key`, each file read once (`countsOf`).
struct Counts<'r, 's, 'c> {
    code: &'r CodeReads<'s, 'c>,
    files: HashMap<String, CodeFile>,
    read: HashMap<String, HashMap<String, Value>>,
}

impl Counts<'_, '_, '_> {
    fn of(&mut self, path: &str) -> Result<&HashMap<String, Value>, StoreError> {
        if !self.read.contains_key(path) {
            let functions = match self.files.get(path) {
                None => HashMap::new(),
                Some(file) => counted(self.code, file)?,
            };
            self.read.insert(path.to_owned(), functions);
        }
        Ok(&self.read[path])
    }
}

/// `counted`: a file's stored functions by identity; empty when its count is not stored.
fn counted(
    code: &CodeReads<'_, '_>,
    file: &CodeFile,
) -> Result<HashMap<String, Value>, StoreError> {
    let Some(count) = code.count(file)? else {
        return Ok(HashMap::new());
    };
    let functions = match &count.functions {
        Value::Array(items) => items.as_slice(),
        Value::Null => &[],
        _ => return Err(not_readable(code, "counts.functions is no array")),
    };
    Ok(functions
        .iter()
        .map(|f| (count_key(&file.path, f), f.clone()))
        .collect())
}

fn not_readable(_code: &CodeReads<'_, '_>, reason: &str) -> StoreError {
    StoreError::Decode {
        store: "code.sqlite".into(),
        column: "functions".into(),
        reason: reason.to_owned(),
    }
}

/// `fromState`: a state with its function's line and decisions from the file's count.
fn from_state(
    code: &CodeReads<'_, '_>,
    counts: &mut Counts<'_, '_, '_>,
    s: &CodeState,
) -> Result<ReportFunction, StoreError> {
    let function = counts.of(&s.check.path)?.get(&check_key(&s.check));
    let line = match function {
        None => Value::Null,
        // `fn.range.startLine`: a count without `range` throws in TypeScript.
        Some(f) => match f.get("range") {
            None | Some(Value::Null) => return Err(not_readable(code, "a function has no range")),
            Some(range) => range.get("startLine").cloned().unwrap_or(Value::Null),
        },
    };
    let decisions = function
        .and_then(|f| f.get("decisions"))
        .filter(|d| !d.is_null())
        .cloned()
        .unwrap_or(Value::Object(Default::default()));
    Ok(ReportFunction {
        check: s.check.clone(),
        line,
        outcome: s.outcome,
        complexity: s.value,
        threshold: s.threshold,
        decisions,
        changed_at: Some(s.changed_at),
        coverage: None,
    })
}

/// A JavaScript number's value for `(a.line ?? 0) - (b.line ?? 0)`; `NaN` for anything else.
fn js_number(value: &Value) -> f64 {
    match value {
        Value::Null => 0.0,
        Value::Int(n) => *n as f64,
        Value::Real(x) => *x,
        _ => f64::NAN,
    }
}

/// `readCodeReport(main, code, worktreeId, policy, { paths: null, ... })`.
pub fn read_code_report(
    main: &Snapshot<'_>,
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
    policy: &ComplexityPolicy,
    options: &ReportOptions<'_>,
) -> Result<CodeReport, StoreError> {
    read_report(main, code, worktree_id, policy, options, None)
}

/// The extra inputs of a named report. The CLI owns filesystem and hash operations.
pub struct Named<'a> {
    pub paths: &'a [String],
    pub disk: &'a dyn Fn(&CodeFile) -> Option<(String, i64)>,
    pub command: &'a str,
    pub policy: &'a squeal_json::Object,
}

pub fn read_report(
    main: &Snapshot<'_>,
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
    policy: &ComplexityPolicy,
    options: &ReportOptions<'_>,
    named: Option<&Named<'_>>,
) -> Result<CodeReport, StoreError> {
    let keep = |path: &str| {
        named.is_none_or(|n| {
            n.paths
                .iter()
                .any(|p| p.is_empty() || std::path::Path::new(path).starts_with(p))
        })
    };
    let mut files = code.files(worktree_id)?;
    files.retain(|f| keep(&f.path));
    let all = code.states(worktree_id)?;
    let states: Vec<CodeState> = all
        .iter()
        .filter(|s| s.measure == Measure::Complexity)
        .cloned()
        .collect();
    let failed = read_uncountable(code, worktree_id)?;
    let uncountable = uncountable_files(code, &failed, &files)?;
    let since = if options.changed {
        Some(code_since(main, worktree_id, options.shell)?)
    } else {
        None
    };
    let changed: Option<HashSet<CodeCheck>> = match &since {
        None => None,
        Some(None) => Some(HashSet::new()),
        Some(Some(since)) => Some(changed_since(code, worktree_id, &states, since)?),
    };
    let to = if options.told {
        Some(told_to(main, worktree_id, options.shell)?)
    } else {
        None
    };
    let told: Option<HashSet<CodeCheck>> = match &to {
        None => None,
        Some(None) => Some(HashSet::new()),
        Some(Some(to)) => Some(
            told_over(code, &all, &to.consumers, &[Measure::Complexity])?
                .into_iter()
                .map(|s| s.check)
                .collect(),
        ),
    };
    let mut behind = HashMap::new();
    let mut functions = if let Some(n) = named {
        crate::named::functions(
            code,
            worktree_id,
            n,
            &files,
            &all,
            &uncountable,
            &mut behind,
        )?
    } else {
        let mut counts = Counts {
            code,
            files: files.iter().map(|f| (f.path.clone(), f.clone())).collect(),
            read: HashMap::new(),
        };
        let mut functions = Vec::new();
        for s in &states {
            let listed =
                s.outcome == Outcome::Fail || (changed.is_some() && s.outcome == Outcome::Pass);
            if listed {
                functions.push(from_state(code, &mut counts, s)?);
            }
        }
        functions
    };
    functions.retain(|f| {
        changed.as_ref().is_none_or(|c| c.contains(&f.check))
            && told.as_ref().is_none_or(|t| t.contains(&f.check))
    });
    functions.sort_by(|a, b| {
        let recency = if named.is_none() {
            b.changed_at.cmp(&a.changed_at)
        } else {
            std::cmp::Ordering::Equal
        };
        recency
            .then_with(|| options.collation.compare(&a.check.path, &b.check.path))
            .then_with(|| {
                let d = js_number(&a.line) - js_number(&b.line);
                d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    let mut report_files = match &to {
        None => not_judged(code, &files, &states, &uncountable, &behind)?,
        Some(to) => changed_files(main, code, worktree_id, to.as_ref())?,
    };
    report_files.retain(|f| keep(&f.path));
    let coverage = if named.is_some() {
        None
    } else {
        coverage_part(
            code,
            worktree_id,
            &all,
            since.as_ref(),
            to.as_ref(),
            options.collation,
        )?
    };
    Ok(CodeReport {
        paths: named.map(|n| n.paths.to_vec()),
        threshold: policy.threshold,
        max_file_bytes: policy.max_file_bytes,
        told: to.map(|t| t.map(|t| t.scope)),
        changed_since: since,
        functions,
        files: report_files,
        coverage,
    })
}

/// `changedSince`: the complexity states whose last transition is in `since`'s revisions.
fn changed_since(
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
    states: &[CodeState],
    since: &CodeSince,
) -> Result<HashSet<CodeCheck>, StoreError> {
    let mut out = HashSet::new();
    for s in states {
        let last = code.last_transition(worktree_id, &s.check, Measure::Complexity)?;
        if last.is_some_and(|t| is_own(&since.bound, t.revision as f64)) {
            out.insert(s.check.clone());
        }
    }
    Ok(out)
}

/// `notJudged`: too big, could not count, not counted yet, parse errors, by path.
fn not_judged(
    code: &CodeReads<'_, '_>,
    files: &[CodeFile],
    states: &[CodeState],
    uncountable: &HashMap<String, Value>,
    behind: &HashMap<String, ReportFile>,
) -> Result<Vec<ReportFile>, StoreError> {
    let mut unknown: HashMap<&str, i64> = HashMap::new();
    for s in states.iter().filter(|s| s.outcome == Outcome::Unknown) {
        *unknown.entry(&s.check.path).or_default() += 1;
    }
    let mut out = Vec::new();
    for f in files {
        if let Some(late) = behind.get(&f.path) {
            out.push(late.clone());
            continue;
        }
        let reason = if f.too_big {
            FileReason::TooBig
        } else if let Some(spent) = uncountable.get(&f.path) {
            FileReason::CouldNotCount {
                error: spent.get("error").cloned(),
            }
        } else {
            match code.count(f)? {
                None => FileReason::NotCounted,
                Some(count) if errors_empty(&count.errors) => continue,
                Some(_) => FileReason::ParseError {
                    unknown: unknown.get(f.path.as_str()).copied().unwrap_or(0),
                },
            }
        };
        out.push(ReportFile {
            path: f.path.clone(),
            size: f.size,
            reason,
        });
    }
    Ok(out)
}

/// `count.errors.length === 0`.
fn errors_empty(errors: &Value) -> bool {
    match errors {
        Value::Array(items) => items.is_empty(),
        Value::String(text) => text.is_empty(),
        _ => false,
    }
}

/// `changedFiles`: with `--told`, the files its consumers changed that are too big or could not
/// be counted, the newest edit first.
fn changed_files(
    main: &Snapshot<'_>,
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
    to: Option<&ToldTo>,
) -> Result<Vec<ReportFile>, StoreError> {
    let mut bounds = Vec::new();
    for consumer in to.map(|t| t.consumers.as_slice()).unwrap_or_default() {
        bounds.extend(code_seen_up_to(main, consumer)?);
    }
    Ok(changed_not_judged(code, worktree_id, &bounds)?
        .into_iter()
        .map(|c| ReportFile {
            path: c.file.path,
            size: c.file.size,
            reason: match c.failure {
                None => FileReason::TooBig,
                Some(f) => FileReason::CouldNotCount {
                    error: f.get("error").cloned(),
                },
            },
        })
        .collect())
}
