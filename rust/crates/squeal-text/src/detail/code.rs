//! Status's complexity and coverage lines (`codeStatusLines`, `coverageStatusLines`,
//! `src/core/status/code-status.ts`, spec 015 D6, D9). The code store read (`codeStatusOf`)
//! is `squeal-sections`'.

use squeal_json::{JsString, Value};

use crate::decode::{DecodeError, Decoded, Fields, list, number, object, one_of, texts};
use crate::js;
use crate::js::num;
use crate::words::plural;

/// `CodeStatus["since"]` and `LintStatus["since"]`: which session a count starts at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Since {
    Session,
    Oldest,
}

impl Since {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        one_of(
            value,
            what,
            &[("session", Since::Session), ("oldest", Since::Oldest)],
        )
    }

    /// `SINCE[since]`.
    pub fn words(self) -> &'static str {
        match self {
            Since::Session => "since this session started",
            Since::Oldest => "since the oldest registered session started",
        }
    }
}

/// A coverage check: `crap` or `uncovered`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverageCheck {
    Crap,
    Uncovered,
}

/// `CodeCoverageStatus["unknown"]`'s causes, with `CAUSES`' words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnknownCause {
    NoRecord,
    Skipped,
    Unkeyed,
    Unread,
    NoLoader,
}

impl UnknownCause {
    const NAMES: [(&'static str, UnknownCause); 5] = [
        ("no-record", UnknownCause::NoRecord),
        ("skipped", UnknownCause::Skipped),
        ("unkeyed", UnknownCause::Unkeyed),
        ("unread", UnknownCause::Unread),
        ("no-loader", UnknownCause::NoLoader),
    ];

    fn words(self) -> &'static str {
        match self {
            UnknownCause::NoRecord => "from a test file with no coverage record",
            UnknownCause::Skipped => "from a skipped test",
            UnknownCause::Unkeyed => "from a test file Squeal cannot key",
            UnknownCause::Unread => "from a record that cannot vouch for their bytes",
            UnknownCause::NoLoader => "because no test Squeal runs loads them",
        }
    }
}

/// `CodeCoverageStatus`'s fields the line reads.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverageStatus {
    pub threshold: f64,
    pub crap: f64,
    pub uncovered: f64,
    pub waiting_for_runs: f64,
    pub waiting_for_records: f64,
    /// `waitingForImports`: its `files` and `testFiles`.
    pub waiting_for_imports: Option<(f64, f64)>,
    /// `unknown`'s entries in `Object.entries` order.
    pub unknown: Vec<(UnknownCause, f64)>,
    pub not_read: Option<Vec<JsString>>,
    pub checks: Option<Vec<CoverageCheck>>,
}

impl CoverageStatus {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let imports = |v: &Value, w: &str| {
            let i = Fields::of(v, w)?;
            Ok((i.req("files", number)?, i.req("testFiles", number)?))
        };
        let unknown = |v: &Value, w: &str| {
            object(v, w)?
                .iter()
                .map(|(key, n)| {
                    let path = format!("{w}.{key}");
                    let cause = UnknownCause::NAMES
                        .iter()
                        .find(|(name, _)| *key == *name)
                        .map(|(_, c)| *c)
                        .ok_or_else(|| DecodeError(format!("{path}: not a known cause")))?;
                    Ok((cause, number(n, &path)?))
                })
                .collect::<Decoded<Vec<_>>>()
        };
        let check = |v: &Value, w: &str| {
            one_of(
                v,
                w,
                &[
                    ("crap", CoverageCheck::Crap),
                    ("uncovered", CoverageCheck::Uncovered),
                ],
            )
        };
        Ok(CoverageStatus {
            threshold: f.req("threshold", number)?,
            crap: f.req("crap", number)?,
            uncovered: f.req("uncovered", number)?,
            waiting_for_runs: f.req("waitingForRuns", number)?,
            waiting_for_records: f.req("waitingForRecords", number)?,
            waiting_for_imports: f.opt("waitingForImports", imports)?,
            unknown: f.req("unknown", unknown)?,
            not_read: f.opt("notRead", texts)?,
            checks: f.opt("checks", |v, w| list(v, w, check))?,
        })
    }
}

/// `CodeStatus`'s fields the lines read.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeStatus {
    pub threshold: f64,
    pub over: f64,
    pub since_registration: f64,
    pub since: Option<Since>,
    pub pending: f64,
    pub files: f64,
    pub unknown: f64,
    pub uncountable: Option<f64>,
    pub coverage: Option<CoverageStatus>,
    /// `withoutCoverage`: the keys `crap.enabled` and `coverage.untested`, as they are named.
    pub without_coverage: Option<Vec<&'static str>>,
}

impl CodeStatus {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let key = |v: &Value, w: &str| {
            one_of(
                v,
                w,
                &[
                    ("crap.enabled", "crap.enabled"),
                    ("coverage.untested", "coverage.untested"),
                ],
            )
        };
        Ok(CodeStatus {
            threshold: f.req("threshold", number)?,
            over: f.req("over", number)?,
            since_registration: f.req("sinceRegistration", number)?,
            since: f.nullable("since", Since::decode)?,
            pending: f.req("pending", number)?,
            files: f.req("files", number)?,
            unknown: f.req("unknown", number)?,
            uncountable: f.opt("uncountable", number)?,
            coverage: f.opt("coverage", CoverageStatus::decode)?,
            without_coverage: f.opt("withoutCoverage", |v, w| list(v, w, key))?,
        })
    }
}

/// `codeStatusLines(s, command)`: `Complexity: 62 functions over 20, 2 since this session
/// started; squeal code lists them.`, or the count's progress.
pub fn code_status_lines(code: Option<&CodeStatus>, command: &JsString) -> Vec<JsString> {
    let Some(code) = code else {
        return Vec::new();
    };
    let uncountable_n = code.uncountable.unwrap_or(0.0);
    if code.files == 0.0 && uncountable_n == 0.0 {
        return vec!["Complexity: no file counted yet.".into()];
    }
    let progress = format!(
        "counting, {} of {}",
        num(code.files - code.pending),
        plural(code.files, "file")
    );
    let uncountable = if uncountable_n == 0.0 {
        String::new()
    } else {
        format!("; {} could not be counted", plural(uncountable_n, "file"))
    };
    if code.pending > 0.0 && code.over == 0.0 {
        return vec![format!("Complexity: {progress}{uncountable}.").into()];
    }
    let since = code.since.map_or(String::new(), |s| {
        format!(", {} {}", num(code.since_registration), s.words())
    });
    let counting = if code.pending == 0.0 {
        String::new()
    } else {
        format!("; {progress}")
    };
    let unknown = if code.unknown == 0.0 {
        String::new()
    } else {
        format!(
            "; {} in parse errors not judged",
            plural(code.unknown, "function")
        )
    };
    let over = format!(
        "{} over {}",
        plural(code.over, "function"),
        num(code.threshold)
    );
    vec![js![
        "Complexity: ",
        over,
        since,
        counting,
        unknown,
        uncountable,
        "; ",
        command,
        " code lists them."
    ]]
}

fn waits(n: f64) -> &'static str {
    if n == 1.0 { "waits" } else { "wait" }
}

/// `coverageStatusLines(s, command)`: the checks that are on, then which files wait, which read
/// unknown and why, and the test files Squeal does not read; while coverage is off, the keys
/// set that do nothing.
pub fn coverage_status_lines(code: Option<&CodeStatus>, command: &JsString) -> Vec<JsString> {
    let idle = code
        .and_then(|c| c.without_coverage.clone())
        .unwrap_or_default();
    if !idle.is_empty() {
        let verb = if idle.len() == 1 { "does" } else { "do" };
        return vec![
            format!(
                "Coverage is off (coverage.enabled is false), so {} {verb} nothing.",
                idle.join(" and ")
            )
            .into(),
        ];
    }
    let Some(c) = code.and_then(|c| c.coverage.as_ref()) else {
        return Vec::new();
    };
    let checks = c
        .checks
        .clone()
        .unwrap_or(vec![CoverageCheck::Crap, CoverageCheck::Uncovered]);
    if checks.is_empty() {
        return vec![
            "Coverage: no check is on: crap.enabled and coverage.untested are false.".into(),
        ];
    }
    let crap = format!(
        "{} over CRAP {}",
        plural(c.crap, "function"),
        num(c.threshold)
    );
    let mut parts: Vec<JsString> = vec![
        if checks.len() == 2 {
            format!("{crap}, {} untested", num(c.uncovered))
        } else if checks[0] == CoverageCheck::Crap {
            crap
        } else {
            format!("{} untested", plural(c.uncovered, "function"))
        }
        .into(),
    ];
    if let Some((files, test_files)) = c.waiting_for_imports
        && test_files > 0.0
    {
        parts.push(
            format!(
                "{} {} for the imports of {}",
                plural(files, "file"),
                waits(files),
                plural(test_files, "test file")
            )
            .into(),
        );
    }
    if c.waiting_for_runs > 0.0 {
        parts.push(js![
            plural(c.waiting_for_runs, "file"),
            " ",
            waits(c.waiting_for_runs),
            " for test runs, which ",
            command,
            " run --all makes"
        ]);
    }
    if c.waiting_for_records > 0.0 {
        parts.push(
            format!(
                "{} {} for coverage records",
                plural(c.waiting_for_records, "file"),
                waits(c.waiting_for_records)
            )
            .into(),
        );
    }
    if !c.unknown.is_empty() {
        let why: Vec<String> = c
            .unknown
            .iter()
            .map(|(cause, n)| format!("{} {}", num(*n), cause.words()))
            .collect();
        let total = c.unknown.iter().fold(0.0, |sum, (_, n)| sum + n);
        parts.push(format!("{} unknown ({})", plural(total, "file"), why.join(", ")).into());
    }
    if let Some(not_read) = &c.not_read {
        parts.push(js![
            "test files Squeal does not run are not read (",
            crate::js::join(not_read, ", "),
            ")"
        ]);
    }
    vec![js![
        "Coverage: ",
        crate::js::join(&parts, "; "),
        "; ",
        command,
        " code lists them."
    ]]
}
