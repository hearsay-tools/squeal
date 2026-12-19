//! Render stored results, kept failures and logs from the same wire report as JSON.
use super::{text::*, *};
use squeal_keys::failure::{CheckError, cause_text};
use squeal_text::retry::{load_per_cpu_text, ran_where_text};
const WHOLE: &str = "The log covers that whole run, every test file in it, not only this check.";

pub(super) fn results(lines: &mut Vec<String>, d: &Value) {
    for (key, title) in [
        ("results", "Results"),
        ("olderFailures", "Older failures still stored"),
        ("replacedFailures", "Replaced failures"),
    ] {
        let entries = array(&d[key]);
        if entries.is_empty() {
            if key == "results" {
                lines.push("Results: none stored".into())
            }
            continue;
        }
        if key != "results" {
            lines.push(String::new())
        }
        lines.push(format!("{title} ({}, newest first):", entries.len()));
        for e in entries {
            entry(lines, d, e)
        }
    }
}
fn entry(lines: &mut Vec<String>, d: &Value, e: &Value) {
    let kept = e.get("failure").is_some();
    let r = if kept { &e["failure"] } else { &e["result"] };
    let p = &r["provenance"];
    let import = str_of(&p["worktreeId"])
        .strip_prefix("import:")
        .filter(|_| !kept);
    let place = import
        .map(|id| format!("imported from {}", imported(d, id)))
        .unwrap_or_else(|| where_run(d, p));
    let outcome = if kept {
        "REPLACED".into()
    } else {
        str_of(&r["outcome"]).to_uppercase()
    };
    let dirty = if p["dirty"].as_bool() == Some(true) {
        "dirty"
    } else {
        "clean"
    };
    lines.push(format!(
        "  {outcome:<4}  {}  {place}, revision {}, commit {}, {dirty}",
        timestamp(&p["recordedAt"]),
        n(&p["revision"]),
        commit(&p["commit"])
    ));
    let remote = e["remote"]
        .as_js_str()
        .map(|r| format!(", {}", ran_where_text(r, "remote")))
        .unwrap_or_default();
    let mut run = format!(
        "        run {}{remote}, {}, key {}",
        str_of(&p["runId"]),
        ms(&r["durationMs"]),
        short(&r["key"])
    );
    let replaced = &d["replacedAtKey"];
    if kept {
        run.push_str(&format!(
            ", {}",
            load_per_cpu_text(number(&r["loadPerCpu"]))
        ))
    } else if replaced["key"] == r["key"] && replaced["runId"] == p["runId"] {
        run.push_str(", replaced the result behind this worktree's known state")
    }
    lines.push(run);
    if kept {
        let by = &r["replacedBy"];
        lines.push(format!(
            "        replaced by PASS {} ({}, run {})",
            timestamp(&by["recordedAt"]),
            where_run(d, by),
            str_of(&by["runId"])
        ))
    }
    let none = if import.is_some() {
        "none, an imported result has no run log"
    } else {
        "run record pruned"
    };
    lines.push(format!(
        "        log: {}",
        e["logDir"].as_str().unwrap_or(none)
    ));
    if let Some(summary) = r["summary"].as_str() {
        lines.push(format!("        {summary}"))
    }
    let errors = if kept { &e["errors"] } else { &r["errors"] };
    if errors.is_null() {
        lines.push("        failure text pruned: its errors and stack are gone".into())
    }
    for err in array(errors) {
        let parsed = CheckError::from(err);
        let mut text = err["stack"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| format!("{}: {}", parsed.name, parsed.message));
        if let Some(code) = err["code"].as_str()
            && !text.contains(code)
        {
            text.push_str(&format!("\ncode: {code}"))
        }
        for cause in parsed.causes {
            text.push_str(&format!("\nCaused by: {}", cause_text(&cause)))
        }
        if err.get("diff") != Some(&Value::Null) {
            text.push('\n');
            text.push_str(str_of(&err["diff"]))
        }
        lines.extend(text.split('\n').map(|l| format!("        {l}")))
    }
}
fn gap(g: &str) -> &'static str {
    match g {
        "no-state" => "this worktree has no known state of the check and holds no failure of it",
        "no-origin" => "the known state names no origin",
        "replaced" => {
            "a later run replaced the result behind the known state at its key and no producing run is recorded"
        }
        "producer-pruned" => {
            "the run that produced the known state has no run record left (pruned)"
        }
        "not-stored" => "no result is stored at this worktree's key (pruned)",
        _ => "no stored result, or several, fit the known state",
    }
}

pub(super) fn log_lines(lines: &mut Vec<String>, d: &Value, c: &CheckId) {
    let log = &d["runLog"];
    if log.is_null() {
        if let Some(u) = d.get("unknownRun") {
            unknown(lines, d, u)
        } else {
            lines.push(format!(
                "Run log: unknown, {}",
                gap(str_of(&d["runLogUnavailable"]))
            ))
        }
        return;
    }
    if let Some(id) = str_of(&log["worktreeId"]).strip_prefix("import:") {
        lines.push(format!(
            "Run log: none, the result was imported from {}",
            imported(d, id)
        ));
        return;
    }
    let mut place = where_run(d, log);
    if log["worktreeId"] != d["worktreeId"] && d["knownState"]["origin"]["kind"] == "inherited" {
        place.push_str(" (inherited)")
    }
    let file = log::label(c);
    let run = str_of(&log["runId"]);
    let path = str_of(&log["path"]);
    let console = &log["console"];
    if log["state"] == "pruned" {
        lines.push(format!(
            "Run log: {path} was pruned; run {run} in {place} left no output"
        ));
        return;
    }
    if log["state"] == "not-vitest" {
        lines.push(format!(
            "Run log: none, run {run} in {place} wrote no vitest.log"
        ));
        lines.push(format!(
            "  Its runner's output is under {}",
            path.trim_end_matches("/vitest.log")
        ));
        if !console.is_null() {
            lines.push(format!("  No console of {file} was captured in this run."))
        }
        return;
    }
    lines.push(format!("Run log: {path}"));
    let node = log["state"] == "node-test";
    let what = if log["fromProducer"].as_bool() == Some(true) {
        "the known state; its stored result was replaced or pruned, so the log holds its output and the results above do not."
    } else {
        "the result shown."
    };
    let about = if node {
        format!(
            "Under node:test {file} has its own logs: stdout above, stderr {}.",
            str_of(&log["stderrPath"])
        )
    } else {
        WHOLE.to_owned()
    };
    lines.push(format!("  Run {run} in {place} produced {what} {about}"));
    let (source, it) = if node {
        ("these logs", "them")
    } else {
        ("this log", "it")
    };
    if console.is_null() {
        lines.push(format!(
            "  --include-logs prints the console lines of {file} from {it}."
        ));
        return;
    }
    console_lines(
        lines,
        console,
        &format!("Console of {file} in {source}"),
        false,
    )
}
fn console_lines(lines: &mut Vec<String>, console: &Value, title: &str, unknown: bool) {
    lines.push(String::new());
    let total = n(&console["total"]);
    let kept = array(&console["lines"]);
    if total == 0 {
        lines.push(format!("{title}: none"));
        return;
    }
    let count = if unknown {
        format!("{} of {total} lines", kept.len())
    } else if total > kept.len() as i64 {
        format!("first {} of {total} lines", n(&console["limit"]))
    } else {
        squeal_code::words::plural(total, "line")
    };
    lines.push(format!("{title} ({count}):"));
    lines.extend(kept.iter().map(|l| format!("  {}", str_of(l))))
}
fn unknown(lines: &mut Vec<String>, d: &Value, u: &Value) {
    let mut run = format!(
        "{} in {}",
        u["runId"].as_str().unwrap_or("unknown"),
        where_run(d, u)
    );
    if let Some(n) = u["revision"].as_i64() {
        run.push_str(&format!(" at revision {n}"))
    }
    let reason = match str_of(&u["missing"]) {
        "older-daemon" => Some("a Squeal daemon older than this release recorded this UNKNOWN and kept no record of its run".into()),
        "pruned" => Some(format!("run {run} ended this check UNKNOWN, and its run record and log were pruned")),
        "never-written" if u["runId"].is_null() => Some("no run ended this check UNKNOWN (its runner, install or environment failed before one ran), so none was written".into()),
        "never-written" => Some(format!("run {run} ended this check UNKNOWN and never wrote its log")),
        _ => None,
    };
    if let Some(reason) = reason {
        lines.push(format!("Run log: none; {reason}"));
        return;
    }
    let log = &u["log"];
    let path = str_of(&log["path"]);
    if log["state"] == "not-vitest" {
        lines.push(format!("Run log: none, run {run} wrote no vitest.log"));
        lines.push(format!(
            "  Run {run} ended this check UNKNOWN; its runner's output is under {}",
            path.trim_end_matches("/vitest.log")
        ))
    } else {
        lines.push(format!("Run log: {path}"));
        let note = if log["state"] == "node-test" {
            format!("Its stderr log: {}.", str_of(&log["stderrPath"]))
        } else {
            WHOLE.into()
        };
        lines.push(format!("  Run {run} ended this check UNKNOWN. {note}"))
    }
    if !log["console"].is_null() {
        console_lines(
            lines,
            &log["console"],
            "Console of this check's test file in the log",
            true,
        )
    }
}
