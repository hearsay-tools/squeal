//! The newest commit report's line (`readCommitLine`, `src/core/state/groups.ts`): the report as
//! `parseCommitReport` reads it (`src/core/commit/report.ts`) and its words (`commitLine`,
//! `commitReportText`, `src/core/commit/text.ts`).

use squeal_json::{JsString, Object, Value};
use squeal_store::{Snapshot, StoreError};

use crate::js::{around, join};
use crate::reads::{meta_json, meta_key};
use crate::text::plural;

/// `isCount`: a safe integer, not negative.
fn count(value: Option<&Value>) -> Option<i64> {
    match value? {
        Value::Int(n) if *n >= 0 && *n <= squeal_json::MAX_SAFE_INTEGER => Some(*n),
        Value::Real(x) if x.fract() == 0.0 && *x >= 0.0 && *x <= 9_007_199_254_740_991.0 => {
            Some(*x as i64)
        }
        _ => None,
    }
}

fn counts<const N: usize>(raw: &Value, keys: [&str; N]) -> Option<[i64; N]> {
    let Value::Object(_) = raw else { return None };
    let mut out = [0; N];
    for (at, key) in keys.iter().enumerate() {
        out[at] = count(raw.get(key))?;
    }
    Some(out)
}

const TEST_KEYS: [&str; 5] = ["files", "failures", "notDetermined", "running", "unknown"];
const LINT_KEYS: [&str; 3] = ["findings", "notDetermined", "running"];
const TOOL_KEYS: [&str; 4] = ["files", "findings", "notDetermined", "running"];

struct Tool {
    tool: JsString,
    files: i64,
    findings: i64,
    not_determined: i64,
    running: i64,
    unlisted: i64,
}

struct Lint {
    findings: i64,
    not_determined: i64,
    running: i64,
    tools: Option<Vec<Tool>>,
    not_run: Option<JsString>,
}

enum Report {
    Failed {
        commit: JsString,
        failed: JsString,
    },
    Done {
        commit: JsString,
        tests: [i64; 5],
        untracked: i64,
        unanswered: i64,
        files: Vec<Value>,
        lint: Option<Lint>,
        updated: bool,
    },
}

/// `readCommitLine`: the newest report's line; `None` without one.
pub fn commit_line(s: &Snapshot<'_>, wt: &str) -> Result<Option<Value>, StoreError> {
    let Some(row) = meta_json(s, &meta_key("commit-reports:", wt))? else {
        return Ok(None);
    };
    if row.get("seen").and_then(Value::as_js_str).is_none() {
        return Ok(None);
    }
    let Some(reports) = row.get("reports").and_then(Value::as_array) else {
        return Ok(None);
    };
    Ok(reports.iter().find_map(parse).map(|report| line(&report)))
}

fn parse(raw: &Value) -> Option<Report> {
    let Value::Object(_) = raw else { return None };
    let commit = raw.get("commit")?.as_js_str()?.clone();
    count(raw.get("revision"))?;
    count(raw.get("at"))?;
    if let Some(failed) = raw.get("failed").and_then(Value::as_js_str) {
        let failed = failed.clone();
        return Some(Report::Failed { commit, failed });
    }
    let tests_raw = raw.get("tests")?;
    let tests = counts(tests_raw, TEST_KEYS)?;
    let lint = match raw.get("lint") {
        None => None,
        Some(lint) => Some(lint_of(lint)?),
    };
    let positive = |key: &str| count(tests_raw.get(key)).filter(|n| *n > 0).unwrap_or(0);
    Some(Report::Done {
        commit,
        tests,
        updated: raw["updated"].as_bool() == Some(true),
        untracked: positive("untracked"),
        unanswered: positive("unanswered"),
        files: not_determined(tests_raw.get("notDeterminedFiles")),
        lint,
    })
}

fn lint_of(raw: &Value) -> Option<Lint> {
    let [findings, not_determined, running] = counts(raw, LINT_KEYS)?;
    let tools = raw.get("tools").and_then(Value::as_array).map(|tools| {
        tools
            .iter()
            .filter_map(|entry| {
                let [files, findings, not_determined, running] = counts(entry, TOOL_KEYS)?;
                let tool = entry.get("tool")?.as_js_str()?.clone();
                let unlisted = count(entry.get("unlisted")).filter(|n| *n > 0).unwrap_or(0);
                Some(Tool {
                    tool,
                    files,
                    findings,
                    not_determined,
                    running,
                    unlisted,
                })
            })
            .collect()
    });
    let not_run = raw.get("notRun").and_then(Value::as_js_str).cloned();
    Some(Lint {
        findings,
        not_determined,
        running,
        tools,
        not_run,
    })
}

/// `notDeterminedOf`: each entry with a project, a path and its `through` paths.
fn not_determined(raw: Option<&Value>) -> Vec<Value> {
    let Some(entries) = raw.and_then(Value::as_array) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let Value::Object(_) = entry else { return None };
            let project = entry.get("project")?.as_js_str()?;
            let path = entry.get("path")?.as_js_str()?;
            let through = entry.get("through")?.as_array()?;
            if !through.iter().all(|p| p.as_js_str().is_some()) {
                return None;
            }
            let unanswered = entry.get("unanswered").and_then(Value::as_array);
            let silent: Vec<Value> = match unanswered {
                Some(list) => through
                    .iter()
                    .filter(|p| list.contains(p))
                    .cloned()
                    .collect(),
                None => Vec::new(),
            };
            let mut o = Object::new();
            o.insert("project", project.clone());
            o.insert("path", path.clone());
            o.insert("through", Value::Array(through.clone()));
            if let Some(more) = count(entry.get("more")).filter(|n| *n > 0) {
                o.insert("more", more);
            }
            if entry.get("deleted").and_then(Value::as_bool) == Some(true) {
                o.insert("deleted", true);
            }
            if !silent.is_empty() {
                o.insert("unanswered", Value::Array(silent));
            }
            Some(Value::Object(o))
        })
        .collect()
}

/// `commitLine`.
fn line(report: &Report) -> Value {
    let (commit, text) = match report {
        Report::Failed { commit, failed } => {
            let mut text = JsString::from("Commit ");
            text.push_js(&short(commit));
            text.push_str(": no report (");
            text.push_js(failed);
            text.push_str(")");
            (commit, text)
        }
        Report::Done { commit, .. } => (commit, report_text(report)),
    };
    let mut o = Object::new();
    o.insert("commit", commit.clone());
    o.insert("text", text);
    if let Report::Done { tests, files, .. } = report
        && tests[2] > 0
        && !files.is_empty()
    {
        o.insert(
            "notDetermined",
            squeal_json::object! { "count" => tests[2], "files" => Value::Array(files.clone()) },
        );
    }
    Value::Object(o)
}

/// `commitText`: git's short form, the first 7 code units.
fn short(commit: &JsString) -> JsString {
    commit.slice(0, 7.min(commit.len_utf16()))
}

/// `commitReportText` of a report that is not a failed one.
fn report_text(report: &Report) -> JsString {
    let Report::Done {
        commit,
        tests,
        untracked,
        unanswered,
        lint,
        updated,
        ..
    } = report
    else {
        unreachable!("a failed report has its own words")
    };
    let [_, failures, not_determined, running, unknown] = *tests;
    let mut parts = vec![JsString::from(plural(failures, "known failure").as_str())];
    if let Some(lint) = lint {
        // The one update is final. A residual count says what was pending
        // when this report was made, not what the lint lane is doing now.
        let phase = if *updated {
            "pending at report time"
        } else {
            "still running"
        };
        parts.extend(lint_parts(lint, phase));
    }
    let untracked = (*untracked).min(not_determined);
    let unanswered = (*unanswered).min(not_determined - untracked);
    let unstaged = not_determined - untracked - unanswered;
    let mut push = |text: String| parts.push(JsString::from(text.as_str()));
    if unstaged > 0 {
        push(format!(
            "{} not determined (unstaged changes)",
            plural(unstaged, "test file")
        ));
    }
    if untracked > 0 {
        push(format!(
            "{} not determined (untracked files)",
            plural(untracked, "test file")
        ));
    }
    if unanswered > 0 {
        push(format!(
            "{} not determined (git did not answer)",
            plural(unanswered, "test file")
        ));
    }
    if running > 0 {
        push(format!("{} still running", plural(running, "test file")));
    }
    if unknown > 0 {
        push(format!("{} unknown", plural(unknown, "test file")));
    }
    let mut text = around("Commit ", &short(commit), ": ");
    text.push_js(&join(&parts, "; "));
    text
}

fn lint_parts(lint: &Lint, phase: &str) -> Vec<JsString> {
    let Some(tools) = &lint.tools else {
        let mut more = vec![format!("lint {}", plural(lint.findings, "finding"))];
        if lint.not_determined > 0 {
            more.push(format!(
                "{} not determined",
                plural(lint.not_determined, "file")
            ));
        }
        if lint.running > 0 {
            more.push(format!("{} {phase}", plural(lint.running, "file")));
        }
        return vec![JsString::from(more.join(", ").as_str())];
    };
    if tools.is_empty() {
        let reason = lint
            .not_run
            .clone()
            .unwrap_or_else(|| JsString::from("no tool checked a file"));
        return vec![around("lint not run (", &reason, ")")];
    }
    tools.iter().map(|t| tool_part(t, phase)).collect()
}

fn tool_part(t: &Tool, phase: &str) -> JsString {
    let listed = if t.unlisted > 0 {
        "listed file"
    } else {
        "file"
    };
    let of = format!("of {}", plural(t.files, listed));
    let complete = t.files - t.not_determined - t.running;
    let head = around("lint (", &t.tool, "): ");
    let tail = |text: String| {
        let mut out = head.clone();
        out.push_str(&text);
        out
    };
    if complete == t.files && t.unlisted == 0 {
        return tail(format!(
            "{} in {} {of}",
            plural(t.findings, "finding"),
            t.files
        ));
    }
    let mut open = Vec::new();
    if t.unlisted > 0 {
        open.push(format!(
            "{} not listed yet",
            plural(t.unlisted, "changed file")
        ));
    }
    if t.running > 0 {
        open.push(format!("{} {of} {phase}", t.running));
    }
    if t.not_determined > 0 {
        let of = if t.running > 0 {
            String::new()
        } else {
            format!(" {of}")
        };
        open.push(format!("{}{of} not determined", t.not_determined));
    }
    if complete > 0 {
        let at = if complete == t.files {
            format!("{} {of}", t.files)
        } else {
            format!("the other {complete}")
        };
        open.push(format!("{} in {at}", plural(t.findings, "finding")));
    }
    tail(open.join(", "))
}

#[test]
fn final_lint_progress_is_a_snapshot_not_live_activity() {
    for (tools, expected) in [
        ("", "87 files pending at report time"),
        (
            r#", "tools":[{"tool":"lint","files":151,"findings":0,"notDetermined":0,"running":87}]"#,
            "87 of 151 files pending at report time",
        ),
    ] {
        let raw = squeal_json::parse(&format!(
            r#"{{"commit":"abc","revision":1,"at":10,"updated":true,
          "tests":{{"files":0,"failures":0,"notDetermined":0,"running":0,"unknown":0}},
          "lint":{{"findings":0,"notDetermined":0,"running":87{tools}}}}}"#
        ))
        .unwrap();
        let line = line(&parse(&raw).unwrap());
        assert!(line["text"].as_str().unwrap().contains(expected), "{line}");
    }
}

#[test]
fn review_lint_snapshot_and_live_counts() {
    for (updated,word) in [(true,"pending at report time"),(false,"still running")] {
        let raw=squeal_json::parse(&format!(r#"{{"commit":"abc","revision":1,"at":10,"updated":{updated},"tests":{{"files":0,"failures":0,"notDetermined":0,"running":0,"unknown":0}},"lint":{{"findings":0,"notDetermined":0,"running":87,"tools":[{{"tool":"lint","files":151,"findings":0,"notDetermined":0,"running":87}}]}}}}"#)).unwrap();
        let row=line(&parse(&raw).unwrap());
        println!("LINT,{updated},{row}");
        assert!(row["text"].as_str().unwrap().contains(&format!("87 of 151 files {word}")));
    }
}
