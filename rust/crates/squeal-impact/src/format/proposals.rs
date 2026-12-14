use super::*;

fn has(n: i64) -> String {
    format!("{} {}", files(n), if n == 1 { "has" } else { "have" })
}
fn paths(list: &[&str]) -> String {
    if list.len() > 10 {
        return format!(
            "{} and {} more (--json lists every one)",
            list[..10].join(", "),
            list.len() - 10
        );
    }
    match list.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => list.join(""),
    }
}
fn records(p: &Value, lines: &mut Lines) {
    let count = has(n(&p["testFiles"]));
    let share = pct(number(&p["share"]));
    lines.push(format!("{count} no coverage record at the current inputs, {share} of the suite's seconds, so their pairs read no record or an older inputs' record."));
    let missing = items(&p["noResult"]).iter().map(text).collect::<Vec<_>>();
    if !missing.is_empty() {
        let retry = text(&p["retry"]);
        let count = has(missing.len() as i64);
        let how = if missing.len() <= 10 {
            let who = if missing.len() == 1 { "it" } else { "each" };
            format!(": `{retry} {}` runs {who} once.", missing.join(" "))
        } else {
            format!(
                "; `{retry} <test file>...` runs each once: {}.",
                paths(&missing)
            )
        };
        lines.push(format!("{count} no result at the current inputs{how}"));
    }
    let current = items(&p["current"]).iter().map(text).collect::<Vec<_>>();
    if !current.is_empty() {
        let count = has(current.len() as i64);
        let names = paths(&current);
        let command = text(&p["command"]);
        lines.push(format!("{count} a result and no record: {names}. Squeal re-runs a current result only in a forced checkpoint, {command}, which re-runs every test file, about one run of the whole suite."));
    }
}

pub(super) fn lines(r: &Value) -> Lines {
    let mut lines = vec![];
    for p in items(&r["proposals"]) {
        let command = text(&p["command"]);
        let count = n(&p["testFiles"]);
        match text(&p["kind"]) {
            "start" => {
                let lookups = if yes(&p["runsMissing"]) {
                    "looks up the results stored for their inputs, and runs the test files it finds none for (baseline.onStart is lookup-then-run-missing), up to one run of the whole suite"
                } else {
                    "looks up the results stored for their inputs, in any worktree of this repository, and runs no test"
                };
                lines.push("Impact: no daemon has listed this worktree's test files yet, so Squeal cannot tell what an edit re-runs.".into());
                lines.push(format!("Proposal: {command} lists them and {lookups}. squeal impact then answers, or names what is still missing. squeal impact starts nothing."));
            }
            "warmup" => {
                let listed = if p["testFiles"].is_null() {
                    String::new()
                } else {
                    format!(" ({} listed)", files(count))
                };
                let extra = if r["coverage"] == "on" {
                    "; with coverage on, each test file's coverage record costs about a tenth more CPU in each run"
                } else {
                    ""
                };
                lines.push("Impact: no test file of this worktree has a recorded result, so Squeal cannot tell yet what an edit re-runs.".into());
                lines.push(format!("Proposal: {command} runs every test file without a current result{listed}. It costs about one run of the whole suite{extra}. squeal impact starts nothing."));
            }
            "seconds" => {
                let who = if count == 1 { "it" } else { "them" };
                let verb = if count == 1 { "has" } else { "have" };
                lines.push(format!("{} of the suite {verb} no recorded seconds, left out of every share; {command} runs {who}.",files(count)));
            }
            "coverage" => {
                let keys = items(&p["keys"])
                    .iter()
                    .map(|k| format!("`{}`", text(k)))
                    .collect::<Lines>()
                    .join(" and ");
                let now = if yes(&p["stale"]) {
                    "tell from current records which tests call each file, not from older inputs' records, a proxy"
                } else {
                    "tell which tests call each file"
                };
                lines.push(format!("Proposal: set {keys} in squeal.config.json, then run {command}, so Squeal can {now}. Cost: every Vitest, node:test and Jest file runs once more, because turning coverage on changes their keys, and each later run takes about a tenth more CPU; turning it off again re-runs them once more. squeal impact does not turn coverage on."));
            }
            "records" => records(p, &mut lines),
            _ => {}
        }
    }
    lines
}
