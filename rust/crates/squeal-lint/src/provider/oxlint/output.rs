//! oxlint JSON and diagnostic columns. Never interpret text instead of a report as a pass.
use super::*;
use crate::core::{EslintMessage, eslint_findings};
use squeal_keys::js::js_trim;

pub fn utf16_column(line: &str, column: u32) -> u32 {
    let Some(offset) = column.checked_sub(1) else {
        return column;
    };
    let Some(prefix) = line.as_bytes().get(..offset as usize) else {
        return column;
    };
    String::from_utf8_lossy(prefix).encode_utf16().count() as u32 + 1
}
pub(super) fn first_line(s: &str) -> &str {
    js_trim(js_trim(s).split('\n').next().unwrap_or_default())
}

pub fn parse_run(stdout: &str) -> Result<Value, String> {
    let report = squeal_json::parse(stdout).ok().filter(|v| {
        v["diagnostics"].as_array().is_some() && v["number_of_files"].as_i64().is_some()
    });
    report.ok_or_else(|| first_line(stdout).to_owned())
}
fn plugin_error(s: &str) -> String {
    let lines = s.split('\n').skip(1);
    let error = lines.clone().find(|line| {
        line.split(|c: char| !(c == '_' || c.is_ascii_alphanumeric()))
            .next()
            .is_some_and(|s| s.ends_with("Error"))
    });
    format!(
        "a JS plugin failed: {}",
        js_trim(error.or_else(|| lines.into_iter().next()).unwrap_or(s))
    )
}
fn diagnostic(d: &Value, lines: &[&str]) -> Result<EslintMessage, String> {
    let Some(message) = d["message"].as_js_str() else {
        return Err("invalid oxlint diagnostic".into());
    };
    if d.get("code").is_none() {
        let text = message.to_string_lossy();
        if text.starts_with("Error running JS plugin.") {
            return Err(plugin_error(&text));
        }
    }
    let span = &d["labels"][0]["span"];
    let pos = |key: &str| span[key].as_i64().and_then(|n| u32::try_from(n).ok());
    let line = pos("line");
    let text = line
        .and_then(|n| n.checked_sub(1))
        .and_then(|n| lines.get(n as usize))
        .copied()
        .unwrap_or("");
    Ok(EslintMessage {
        rule_id: d["code"].as_js_str().cloned(),
        message: message.into(),
        severity: if d["severity"] == "error" { 2 } else { 1 },
        line,
        column: pos("column").map(|n| utf16_column(text, n)),
    })
}
fn findings(ds: &[&Value], text: &str) -> LintFileResult {
    if ds.is_empty() {
        return LintFileResult::Findings(vec![]);
    }
    let lines: Vec<_> = text.split('\n').collect();
    let mut messages = vec![];
    for d in ds {
        match diagnostic(d, &lines) {
            Ok(m) => messages.push(m),
            Err(unknown) => {
                return LintFileResult::Unknown {
                    unknown,
                    timed_out: false,
                };
            }
        }
    }
    messages.sort_by_key(|m| (m.line.unwrap_or_default(), m.column.unwrap_or_default()));
    LintFileResult::Findings(eslint_findings(&messages, text))
}
/// Diagnostics for suppressions or other unasked files are not evidence about a named file.
pub fn file_results(diagnostics: &[Value], files: &[LintFile]) -> BTreeMap<String, LintFileResult> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for d in diagnostics {
        if let Some(path) = d["filename"].as_str() {
            groups.entry(path).or_default().push(d);
        }
    }
    files
        .iter()
        .map(|f| {
            (
                f.path.clone(),
                findings(
                    groups.get(f.path.as_str()).map_or(&[], Vec::as_slice),
                    &f.text,
                ),
            )
        })
        .collect()
}
