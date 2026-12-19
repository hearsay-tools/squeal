//! Named reports join counts to states, never the reverse: a function may not yet be judged.
use crate::report::{FileReason, Named, ReportFile, ReportFunction};
use crate::store::{CodeCheck, CodeFile, CodeReads, CodeState, Measure, Outcome};
use crate::words::{no_coverage_words, plural, runner_name, tested, untested};
use squeal_json::{Object, Value, object};
use squeal_store::StoreError;
use std::collections::HashMap;

pub(super) fn functions(
    code: &CodeReads<'_, '_>,
    id: &str,
    request: &Named<'_>,
    files: &[CodeFile],
    states: &[CodeState],
    spent: &HashMap<String, Value>,
    behind: &mut HashMap<String, ReportFile>,
) -> Result<Vec<ReportFunction>, StoreError> {
    let mut by_check: HashMap<&CodeCheck, Measures> = HashMap::new();
    let mut judged: HashMap<&str, Vec<&CodeState>> = HashMap::new();
    for s in states {
        let m = by_check.entry(&s.check).or_default();
        match s.measure {
            Measure::Complexity => {
                m.cc = Some(s);
                judged.entry(&s.check.path).or_default().push(s);
            }
            Measure::Crap => m.crap = Some(s),
            Measure::Uncovered => m.uncovered = Some(s),
        }
    }
    let summary = crate::coverage::read_summary(code, id)?.map_or(Value::Null, Value::Object);
    let policy = &request.policy;
    let exclude = if summary.is_null() {
        policy.get("coverage").and_then(|c| c.get("exclude"))
    } else {
        summary.get("exclude")
    };
    let error = || StoreError::Decode {
        store: "code.sqlite".into(),
        column: "functions".into(),
        reason: "invalid function count or coverage policy".into(),
    };
    let matcher = squeal_policy::InputMatcher::new(
        exclude
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_js_str),
    )
    .map_err(|_| error())?;
    let crap_on = if summary.is_null() {
        ["coverage", "crap"].iter().all(|k| {
            policy
                .get(k)
                .is_some_and(|p| p["enabled"].as_bool() == Some(true))
        })
    } else {
        summary["checks"]
            .as_array()
            .is_none_or(|c| c.iter().any(|v| *v == "crap"))
    };
    let mut out = vec![];
    for f in files {
        let own = judged
            .get(f.path.as_str())
            .map(Vec::as_slice)
            .unwrap_or_default();
        if let Some((blob, size)) = (request.disk)(f)
            && (blob != f.blob
                || (!spent.contains_key(&f.path) && own.iter().any(|s| s.blob != blob)))
        {
            let revision = own.iter().fold(f.revision, |n, s| n.min(s.counted_at));
            behind.insert(
                f.path.clone(),
                ReportFile {
                    path: f.path.clone(),
                    size,
                    reason: FileReason::Pending { revision },
                },
            );
            continue;
        }
        let Some(count) = code.count(f)? else {
            continue;
        };
        let evidence = code
            .meta(&format!("coverage:{id}:{}", f.path))?
            .and_then(|v| squeal_json::parse(&v).ok())
            .filter(|v| v["blob"].as_str().is_some())
            .unwrap_or(Value::Null);
        let excluded = matcher.matches(&f.path);
        for item in count.functions.as_array().ok_or_else(error)? {
            let check = CodeCheck {
                path: f.path.clone(),
                qualified_name: item["qualifiedName"].as_str().ok_or_else(error)?.into(),
                occurrence: item["occurrence"].as_i64().ok_or_else(error)?,
            };
            let m = by_check.get(&check).copied().unwrap_or_default();
            let key = format!("{}\0{}", check.qualified_name, check.occurrence);
            let coverage = if excluded {
                (!summary.is_null() && by_check.contains_key(&check))
                    .then(|| object! {"excluded"=>true})
            } else {
                m.coverage(
                    f,
                    &summary,
                    &evidence["functions"][key.as_str()],
                    crap_on,
                    request.command,
                )
            };
            out.push(ReportFunction {
                check,
                line: item["range"]["startLine"].clone(),
                outcome: m.cc.map_or(Outcome::Pending, |s| s.outcome),
                complexity: number(&item["complexity"]),
                threshold: m.cc.and_then(|s| s.threshold),
                decisions: item["decisions"].clone(),
                changed_at: m.cc.map(|s| s.changed_at),
                coverage,
            });
        }
    }
    Ok(out)
}
fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}
#[derive(Default, Copy, Clone)]
struct Measures<'a> {
    cc: Option<&'a CodeState>,
    crap: Option<&'a CodeState>,
    uncovered: Option<&'a CodeState>,
}
fn measured(s: &CodeState) -> bool {
    matches!(s.outcome, Outcome::Pass | Outcome::Fail)
}
impl Measures<'_> {
    fn coverage(
        self,
        f: &CodeFile,
        summary: &Value,
        evidence: &Value,
        on: bool,
        command: &str,
    ) -> Option<Value> {
        let file = &summary["files"][f.path.as_str()];
        let before = summary.is_null();
        let crap = if before { None } else { self.crap };
        let uncovered = if before { None } else { self.uncovered };
        let mut o = Object::new();
        if crap.is_some() || (on && self.cc.is_some_and(measured)) {
            let state = crap.map_or_else(
                || {
                    if file["state"] == "unknown" {
                        Outcome::Unknown
                    } else {
                        Outcome::Pending
                    }
                },
                |s| s.outcome,
            );
            let mut c = Object::new();
            c.insert("outcome", state.as_str());
            c.insert("value", crap.and_then(|s| s.value));
            if matches!(state, Outcome::Pending | Outcome::Unknown) {
                let unknown = state == Outcome::Unknown;
                let same = file["blob"].as_str()
                    == Some(if unknown {
                        crap.map_or(&f.blob, |s| &s.blob)
                    } else {
                        &f.blob
                    });
                let parse = self.cc.is_some_and(|s| s.outcome == Outcome::Unknown);
                c.insert("reason", reason(file, parse, same, unknown, command));
            }
            o.insert("crap", c);
        } else if uncovered.is_none() {
            return None;
        }
        if !crap.is_some_and(measured)
            && !uncovered.is_some_and(measured)
            && file["state"] == "unknown"
        {
            if let Some(r) = file["runners"].as_array() {
                return Some(
                    object! {"notMeasured"=>r.iter().map(runner_name).collect::<Vec<_>>()},
                );
            }
            if file["cause"] == "no-loader" {
                return Some(object! {"notLoaded"=>true});
            }
        }
        if let Some(s) = uncovered {
            o.insert("uncovered", s.outcome.as_str());
        }
        if summary["children"].as_bool() == Some(true) {
            o.insert("children", true);
        }
        if !before
            && let Some([lines, covered, tests, first @ ..]) =
                evidence.as_array().map(Vec::as_slice)
        {
            o.insert("lines", lines.clone());
            o.insert("covered", covered.clone());
            o.insert("testFiles", tests.clone());
            o.insert("first", first);
        }
        Some(o.into())
    }
}
const NOT_LOADED: &str = "no test Squeal runs loads this file";
fn reason(file: &Value, parse: bool, same: bool, unknown: bool, command: &str) -> String {
    if parse {
        return "it is in a parse error, so its complexity is not judged".into();
    }
    match file["state"].as_str() {
        Some("unknown") => match file["cause"].as_str() {
            Some("no-record") => "a test file that loads this file has no coverage record",
            Some("skipped") => "a test file that loads this file skipped a test",
            Some("unkeyed") => "Squeal cannot key a test file that loads this file",
            Some("unread") => "a coverage record cannot confirm this file's bytes",
            Some("no-loader") => NOT_LOADED,
            _ => "cause unknown",
        }
        .into(),
        Some("pending") => {
            let many = file["waiting"].as_i64().unwrap_or_default();
            let run = file["reason"] == "run";
            let mut text = match file["reason"].as_str() {
                Some("run") => "waits for a test file to run",
                Some("imports") => "waits for a test file's imports",
                _ => "waits for a coverage record",
            }
            .to_string();
            if many > 1 {
                text.push_str(&format!(" ({many} test files wait)"));
            }
            if run {
                text.push_str(&format!(
                    "; {command} run --all runs {}",
                    if many > 1 { "them" } else { "it" }
                ));
            }
            text
        }
        Some("judged") if same && unknown => {
            "the coverage records cannot tell whether it ran".into()
        }
        Some("judged") if same => "cause unknown".into(),
        _ if unknown => "cause unknown".into(),
        _ => "the coverage step has not judged this file's current bytes yet".into(),
    }
}
pub(super) fn words(c: Option<&Value>) -> String {
    let Some(c) = c else { return String::new() };
    if c.get("excluded").is_some() {
        return "; coverage not checked (coverage.exclude)".into();
    }
    if let Some(names) = c["notMeasured"].as_array() {
        return format!("; not measured: {}", no_coverage_words(names));
    }
    if c.get("notLoaded").is_some() {
        return format!("; not measured: {NOT_LOADED}");
    }
    let children = c.get("children").is_some();
    let crap = &c["crap"];
    let outcome = crap["outcome"].as_str();
    let uncovered = c["uncovered"].as_str();
    let mut words = String::new();
    if let Some(state) = outcome {
        if matches!(state, "unknown" | "pending") {
            return format!(
                "; CRAP {state}: {}",
                crap["reason"].as_str().unwrap_or_default()
            );
        }
        words = format!(
            "; CRAP {}{}",
            crate::text::score(number(&crap["value"])),
            if state == "fail" { ", over" } else { "" }
        );
    }
    match uncovered {
        Some(s @ ("unknown" | "pending")) => return format!("; untested {s}"),
        Some("fail") => words.push_str(&format!("; {}", untested(children))),
        _ => {
            if let (Some(lines), Some(covered), Some(n)) = (
                number(&c["lines"]),
                number(&c["covered"]),
                c["testFiles"].as_i64(),
            ) {
                let percent = if lines == 0. {
                    100.
                } else {
                    (covered / lines * 100.).round()
                };
                words.push_str(&format!("; {percent}% of its lines ran"));
                if n != 0 {
                    words.push_str(&format!(" in {}", plural(n, "test file")));
                }
            } else if uncovered == Some("pass") {
                words.push_str(&format!("; {}", tested(children)));
            }
        }
    }
    words
}
