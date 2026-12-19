use super::{Options, records::*};
use squeal_code::words::plural;
use squeal_json::Value;
use squeal_text::{detail::identity::short_commit, retry::load_per_cpu_text, words::cap};
pub(super) fn format(d: &Value, o: &Options) -> String {
    if let Some(m) = d["message"].as_js_str() {
        return m.to_string();
    }
    let mut scope = if o.all {
        "every worktree"
    } else {
        "this worktree"
    }
    .to_owned();
    let mut parts = o.paths.clone();
    for (what, items) in [("checks", &o.checks), ("errors", &o.errors)] {
        if !items.is_empty() {
            parts.push(format!(
                "{what} holding {}",
                items
                    .iter()
                    .map(|s| squeal_json::quote(s))
                    .collect::<Vec<_>>()
                    .join(" or ")
            ));
        }
    }
    if !parts.is_empty() {
        scope.push_str(&format!(" for {}", parts.join(", ")));
    }
    if o.since.is_some() {
        scope.push_str(&format!(" since {}", timestamp(&d["since"])));
    }
    let total = d["total"].as_i64().unwrap_or_default();
    if total == 0 {
        return format!("No stored failures in {scope}.");
    }
    let files = array(&d["failures"]);
    let mut count = if total > files.len() as i64 {
        format!(
            "newest {} of {total}{}",
            files.len(),
            if o.per { " checks" } else { "" }
        )
    } else {
        plural(total, if o.per { "check" } else { "failure" })
    };
    if let Some(n) = d["replaced"].as_i64().filter(|n| *n > 0) {
        count.push_str(&format!(", {n} replaced"));
    }
    if o.per {
        count.push_str(", newest failure of each");
    }
    let mut lines = vec![format!("Failures in {scope} ({count}, newest first):")];
    for f in files {
        let by = &f["replacedBy"];
        let mark = if by.is_null() { "FAIL" } else { "REPLACED" };
        lines.push(format!(
            "  {mark}  {}  {}",
            timestamp(&f["recordedAt"]),
            name(&check(&f["check"]))
        ));
        let here = |v: &Value| where_text(d, v, &v["worktreeRoot"]);
        lines.push(format!(
            "        {}, revision {}, commit {}, {}, {} ms, run {}{}",
            here(f),
            f["revision"].as_i64().unwrap_or_default(),
            short_commit(f["commit"].as_js_str()),
            if f["dirty"].as_bool() == Some(true) {
                "dirty"
            } else {
                "clean"
            },
            number(&f["durationMs"]).unwrap_or_default().round(),
            str_of(&f["runId"]),
            if f["active"].as_bool() == Some(true) {
                ""
            } else {
                ", not a test file here now"
            }
        ));
        if !by.is_null() {
            lines.push(format!(
                "        replaced by PASS {} ({}, run {}), {}",
                timestamp(&by["recordedAt"]),
                here(by),
                str_of(&by["runId"]),
                load_per_cpu_text(number(&f["loadPerCpu"]))
            ));
        }
        if !f["location"].is_null() {
            lines.push(format!(
                "        at {}",
                position(&f["location"], &f["testFileFrame"])
            ));
        }
        if let Some(text) = f["fingerprint"].as_js_str().or(f["summary"].as_js_str()) {
            let line = text.to_string_lossy();
            lines.push(format!(
                "        {}",
                cap(&line.split('\n').next().unwrap_or_default().into(), 160.)
            ));
        }
    }
    lines.push("\nsqueal why '<check>' prints a failure's full output.".into());
    lines.join("\n")
}
