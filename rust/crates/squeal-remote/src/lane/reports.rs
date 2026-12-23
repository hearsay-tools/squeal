use super::*;
use crate::remote_key::merge_core_reports;
fn missing(error: &Value) -> bool {
    std::iter::once(error)
        .chain(list(&error["causes"]))
        .any(|e| {
            e["message"].as_js_str().is_some_and(|s| {
                s.to_string_lossy()
                    .split(['\n', '\r', '\u{2028}', '\u{2029}'])
                    .any(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("fatal: not a git repository")
                            .is_some_and(|tail| {
                                tail.is_empty()
                                    || tail.starts_with(" (or any ")
                                    || tail.starts_with(": ")
                            })
                    })
            })
        })
}
fn checked(result: &Value) -> Value {
    let c = &result["check"];
    object! {"project"=>c["project"].clone(),"path"=>c["testPath"].clone()}
}
pub fn not_a_repository(report: &Value) -> Vec<Value> {
    let mut bad = vec![];
    let mut add = |file: Value| {
        if !contains(&bad, &file) {
            bad.push(file)
        }
    };
    for r in list(&report["results"]) {
        if r["outcome"] == "fail" && list(&r["errors"]).iter().any(missing) {
            add(checked(r))
        }
    }
    for r in list(&report["fileErrors"]) {
        if list(&r["errors"]).iter().any(missing) {
            add(r["testFile"].clone())
        }
    }
    let startup = &report["startupFailure"];
    if missing(&startup["error"]) {
        for f in list(&startup["testFiles"]) {
            add(f.clone());
        }
    }
    bad
}
pub fn without_files(report: &Value, gone: &[Value]) -> Value {
    let mut out = without(report, &["startupFailure"]);
    for key in [
        "completedFiles",
        "results",
        "fileErrors",
        "fileDurations",
        "observed",
        "reads",
        "skippedFiles",
        "focused",
        "remoteRuntimeUnmade",
        "withheld",
        "fileCores",
        "fileRemotes",
    ] {
        if let Some(items) = report[key].as_array() {
            let kept = items
                .iter()
                .filter(|v| match key {
                    "completedFiles" | "withheld" => !contains(gone, v),
                    "results" => !contains(gone, &checked(v)),
                    _ => !contains(gone, &v["testFile"]),
                })
                .cloned()
                .collect::<Vec<_>>();
            out.insert(key, kept);
        }
    }
    let startup = &report["startupFailure"];
    if list(&startup["testFiles"])
        .iter()
        .any(|f| !contains(gone, f))
    {
        out.insert("startupFailure", startup.clone());
    }
    out.into()
}
pub(super) fn defer(report: &mut Value, files: &[Value]) {
    let mut failure = report["startupFailure"].clone();
    let mut all = list(&failure["testFiles"]).to_vec();
    for f in files {
        if !contains(&all, f) {
            all.push(f.clone())
        }
    }
    set(&mut failure, "testFiles", all);
    set(report, "startupFailure", failure);
}
/// Composite rules, including per-file provenance when a proven remote
/// sibling is joined to a locally executed one.
pub fn merge_reports(parts: &[(&str, Value)]) -> Value {
    let reports = parts.iter().map(|(_, r)| r.clone()).collect::<Vec<_>>();
    let end = ["crashed", "timed-out"]
        .into_iter()
        .find(|&e| reports.iter().any(|p| p["end"] == e))
        .unwrap_or("completed");
    let duration = reports
        .iter()
        .filter_map(|p| crate::settings::number(&p["durationMs"]))
        .sum::<f64>();
    let mut out = object! {"end"=>end,"durationMs"=>duration};
    let mut why = JsString::new();
    for (name, r) in parts {
        if let Some(s) = r["failure"].as_js_str() {
            if !why.is_empty() {
                why.push_str("; ")
            }
            why.push_str(name);
            why.push_str(": ");
            why.push_js(s)
        }
    }
    for key in [
        "completedFiles",
        "results",
        "fileErrors",
        "failure",
        "fileDurations",
        "observed",
        "loaded",
        "reads",
        "environmentObserved",
        "skippedFiles",
        "withheld",
        "returned",
        "focused",
        "remoteRuntimeUnmade",
    ] {
        if key == "failure" {
            set(&mut out, key, (!why.is_empty()).then_some(&why));
            continue;
        }
        let all = reports
            .iter()
            .flat_map(|p| list(&p[key]))
            .cloned()
            .collect::<Vec<_>>();
        let keep = match key {
            "completedFiles" | "results" | "fileErrors" => true,
            "fileDurations" | "observed" | "reads" => reports.iter().any(|p| p.get(key).is_some()),
            _ => !all.is_empty(),
        };
        if keep {
            set(&mut out, key, all)
        }
    }
    if let Some(s) = reports.iter().find_map(|p| p.get("startupFailure")) {
        set(&mut out, "startupFailure", s.clone())
    }
    let mut projects = reports
        .iter()
        .flat_map(|p| paths(&p["startedProjects"]))
        .collect::<Vec<_>>();
    projects.sort();
    projects.dedup();
    if !projects.is_empty() {
        set(&mut out, "startedProjects", projects)
    }
    out = merge_core_reports(&out, &reports);
    if let Some(remote) = reports.first().and_then(|r| r.get("remote"))
        && reports
            .iter()
            .all(|r| r.get("fileRemotes").is_none() && r["remote"] == *remote)
    {
        set(&mut out, "remote", remote.clone())
    } else {
        let mut remotes = vec![];
        for r in &reports {
            if let Some(items) = r["fileRemotes"].as_array() {
                remotes.extend_from_slice(items)
            } else if let Some(remote) = r.get("remote") {
                remotes.extend(
                    list(&r["completedFiles"])
                        .iter()
                        .map(|f| object! {"testFile"=>f.clone(),"remote"=>remote.clone()}),
                )
            }
        }
        if !remotes.is_empty() {
            set(&mut out, "fileRemotes", remotes)
        }
    }
    let mut reasons = vec![];
    for reason in reports.iter().filter_map(|r| r.get("notRun")) {
        if reason["kind"] == "several" {
            reasons.extend_from_slice(list(&reason["reasons"]))
        } else {
            reasons.push(reason.clone())
        }
    }
    if !reasons.is_empty() {
        set(
            &mut out,
            "notRun",
            if reasons.len() == 1 {
                reasons.remove(0)
            } else {
                object! {"kind"=>"several","reasons"=>reasons}
            },
        )
    }
    out
}
