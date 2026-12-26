//! `formatWhy`: identity, state, and evidence predating the stored result list.
use super::*;
use squeal_code::words::plural;
use squeal_text::{
    detail::{
        identity::{RevisionCommit, revision_text, short_commit},
        runtime::{RuntimeFilesStatus, runtime_files_lines},
    },
    retry::{RetryCommandWords, recorded_text},
    retry_views::RecordedFacts,
    work::next_step_text::from_base,
};

pub(super) fn n(v: &Value) -> i64 {
    v.as_i64().unwrap_or_default()
}
pub(super) fn short(v: &Value) -> String {
    v.as_js_str()
        .map(|s| s.slice(0, 12).to_string())
        .unwrap_or_default()
}
pub(super) fn commit(v: &Value) -> String {
    short_commit(v.as_js_str()).to_string()
}
pub(super) fn where_run(d: &Value, p: &Value) -> String {
    where_text(d, p, &d["worktreeRoots"][str_of(&p["worktreeId"])])
}
pub(super) fn imported(d: &Value, id: &str) -> String {
    d["importSources"][id]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| format!("import {id}"))
}
pub(super) fn ms(v: &Value) -> String {
    format!(
        "{} ms",
        squeal_json::number(number(v).unwrap_or_default().round())
    )
}
fn durations(v: &Value) -> String {
    let count = n(&v["results"]);
    let skip = n(&v["skip"]);
    let skip = if skip == 0 {
        String::new()
    } else {
        format!(", {skip} skip not timed")
    };
    let times = if count == 1 {
        ms(&v["maxMs"])
    } else {
        format!(
            "min {}, median {}, p95 {}, max {}",
            ms(&v["minMs"]),
            ms(&v["medianMs"]),
            ms(&v["p95Ms"]),
            ms(&v["maxMs"])
        )
    };
    format!(
        "({}, {} pass / {} fail{skip}): {times}",
        plural(count, "result"),
        n(&v["pass"]),
        n(&v["fail"])
    )
}
fn rank(lines: &mut Vec<String>, d: &Value, prefix: &str) {
    if let Some(r) = d.get("rankedBy") {
        let tokens = array(&r["tokens"])
            .iter()
            .map(str_of)
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("{prefix}Slow order: {} runs ahead by evidence: it selects {tokens}, tokens of the files edited",str_of(&r["testFile"])))
    }
}
fn missing(d: &Value) -> String {
    let q = str_of(&d["query"]);
    let candidates = array(&d["candidates"]);
    let mut lines = vec![];
    if candidates.is_empty() {
        let mut msg = format!("No check matches \"{q}\" in this worktree.");
        let count = n(&d["queuedWithoutResult"]);
        if count > 0 {
            let (file, key, it) = if count == 1 {
                ("file is", "its current key", "it")
            } else {
                ("files are", "their current keys", "one of them")
            };
            msg.push_str(&format!(" {count} test {file} queued or running without a result at {key}; a test that has not run yet has no name here, so it may be in {it}."))
        }
        lines.push(msg)
    } else {
        lines.push(format!(
            "\"{q}\" matches {} checks in this worktree:",
            candidates.len()
        ));
        for (i, c) in candidates.iter().enumerate() {
            let mut line = format!("  {}", name(&check(c)));
            let t = &d["candidateDurations"][i];
            if !t.is_null() {
                line.push_str(&format!("  {}", durations(t)))
            }
            lines.push(line)
        }
    }
    rank(&mut lines, d, "");
    lines.join("\n")
}
pub(super) fn format(d: &Value, io: &Io<'_>) -> String {
    if let Some(m) = d["message"].as_js_str() {
        return m.to_string();
    }
    if d["found"].as_bool() != Some(true) {
        return missing(d);
    }
    let c = check(&d["check"]);
    let current = RevisionCommit::decode(&d["commit"], "commit").ok();
    let revision = number(&d["revision"])
        .map(|r| revision_text(r, current.as_ref()).to_string())
        .unwrap_or_else(|| "none recorded".into());
    let mut lines = vec![
        format!("Check: {}", name(&c)),
        format!("Worktree: {}", str_of(&d["worktreeRoot"])),
        format!("Revision: {revision}"),
        String::new(),
    ];
    state(&mut lines, d);
    if let Some(f) = d.get("focused") {
        let run = &f["run"];
        let took = number(&run["durationMs"])
            .map(|n| format!("{:.1} s, ", n / 1000.))
            .unwrap_or_default();
        let since = if run["applies"].as_bool() == Some(true) {
            ""
        } else if f["keyMoved"].as_bool() == Some(true) {
            "; its key moved since"
        } else {
            "; the file's own run stored its result at this key since"
        };
        lines.push(format!("  Focused run at revision {} ({took}log {}): {}, not a stored result; the file's own run decides{since}",n(&run["revision"]),str_of(&run["logDir"]),str_of(&f["result"]["outcome"]).to_uppercase()))
    }
    if let Ok(facts) = RecordedFacts::decode(&d["recorded"], "recorded") {
        let base = squeal_status::base_of(&str_of(&d["worktreeRoot"]).into(), &io.cwd);
        let words = RetryCommandWords {
            command: squeal_status::harness::status_command(
                io.env,
                &std::env::current_exe().unwrap_or_default(),
            ),
            path: from_base(Some(&base), &c.test_path.clone().into()),
        };
        let mut msg =
            recorded_text(&facts, &str_of(&d["worktreeId"]).into(), io.now, &words).to_string();
        if let Some(first) = msg.get_mut(..1) {
            first.make_ascii_uppercase()
        }
        lines.push(format!("  {msg}"));
    }
    notes::changes(&mut lines, d);
    rank(&mut lines, d, "  ");
    notes::notes(&mut lines, d);
    if let Ok(runtime) = RuntimeFilesStatus::decode(&d["runtimeFiles"], "runtimeFiles") {
        lines.extend(
            runtime_files_lines(Some(&runtime))
                .iter()
                .map(ToString::to_string),
        )
    }
    lines.push(String::new());
    let history = array(&d["history"]);
    if history.is_empty() {
        lines.push("History: no transitions in this worktree".into())
    } else {
        lines.push(format!(
            "History ({}, oldest first):",
            plural(history.len() as i64, "transition")
        ));
        for t in history {
            let change = if t["kind"] == "first-seen-fail" {
                "first seen FAIL".into()
            } else {
                format!(
                    "{} -> {}{}",
                    t["from"].as_str().unwrap_or("NONE").to_uppercase(),
                    str_of(&t["to"]).to_uppercase(),
                    if t["kind"] == "fail-changed" {
                        ", failure changed"
                    } else {
                        ""
                    }
                )
            };
            lines.push(format!(
                "  revision {}  {}  {change}",
                n(&t["revision"]),
                timestamp(&t["at"])
            ))
        }
    }
    lines.push(String::new());
    if !d["durations"].is_null() {
        lines.push(format!("Durations {}", durations(&d["durations"])))
    }
    output::results(&mut lines, d);
    lines.push(String::new());
    output::log_lines(&mut lines, d, &c);
    lines.join("\n")
}
fn state(lines: &mut Vec<String>, d: &Value) {
    if let Some(reason) = d["unknownReason"].as_str() {
        lines.push(format!("Known state: unknown: {reason}"));
        return;
    }
    let s = &d["knownState"];
    if s.is_null() {
        lines.push("Known state: none in this worktree".into());
        return;
    }
    let outcome = str_of(&s["outcome"]).to_uppercase();
    let mut head = format!("Known state: {outcome}, {}", str_of(&s["validity"]));
    if let Some(p) = s["pendingPhase"].as_str() {
        head.push_str(&format!(" ({p})"))
    }
    if let Some(r) = s["observedAt"].as_i64() {
        head.push_str(&format!(", observed at revision {r}"))
    }
    if !s["commit"].is_null() {
        head.push_str(&format!(", commit {}", commit(&s["commit"])))
    }
    lines.push(head);
    let origin = &s["origin"];
    if origin["kind"] == "inherited" {
        lines.push(format!(
            "  Origin: inherited from {} at {}",
            where_run(d, origin),
            commit(&origin["commit"])
        ))
    } else if origin["kind"] == "imported" {
        lines.push(format!(
            "  Origin: Imported {outcome} from {}",
            imported(d, str_of(&origin["importId"]))
        ))
    }
    if let Some(summary) = s["summary"].as_str() {
        lines.push(format!("  Summary: {summary}"))
    }
    if !s["location"].is_null() {
        lines.push(format!(
            "  Location: {}",
            position(&s["location"], &d["testFileFrame"])
        ))
    }
    if let Some(fp) = s["fingerprint"].as_str() {
        lines.push(format!("  Fingerprint: {fp}"))
    }
}
